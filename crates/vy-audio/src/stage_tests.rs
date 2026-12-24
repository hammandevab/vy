//! What a list sounds like (SPEC appendix M, SPEC-11.3.15): through the
//! mixer, as a client uses it.

use super::*;
use crate::{files, Mixer, Tab};
use vy_abi::scene::VOICE_BYTES;

const TAB: Tab = 1;

fn head() -> Head {
    Head {
        at: [0.0; 3],
        forward: [0.0, 0.0, 1.0],
        up: [0.0, 1.0, 0.0],
        decay: 0,
        damp: 0,
    }
}

fn voice(key: u32, sound: u32) -> Wish {
    Wish {
        key,
        sound,
        after: 0,
        at: 0,
        from: 0,
        until: 0,
        loop_from: 0,
        loop_to: 0,
        strength: 1_000,
        pitch: 1_000,
        muffle: 0,
        echo: 0,
        priority: 0,
        placed: false,
        place: [0.0; 3],
        near: 0.0,
        far: 0.0,
    }
}

fn placed(key: u32, sound: u32, place: [f32; 3]) -> Wish {
    Wish {
        placed: true,
        place,
        near: 1.0,
        far: 100.0,
        ..voice(key, sound)
    }
}

fn list(head: Head, voices: &[Wish]) -> Vec<u8> {
    let mut b = head.bytes().to_vec();
    voices.iter().for_each(|v| b.extend(v.bytes()));
    assert_eq!(b.len(), 40 + voices.len() * VOICE_BYTES);
    b
}

fn set(m: &mut Mixer, voices: &[Wish]) {
    assert!(m.scene(TAB, &list(head(), voices)));
}

/// A mixer whose tab is heard.
fn mixer() -> Mixer {
    let mut m = Mixer::new();
    m.set_audible(Some(TAB));
    m
}

fn add(m: &mut Mixer, id: u32, rate: u32, pcm: &[i16]) {
    let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
    assert!(m.add(TAB, id, rate, &bytes));
}

fn take(m: &mut Mixer, frames: usize) -> [Vec<i16>; 2] {
    let mut out = vec![0; frames * 2];
    m.mix(&mut out);
    [0, 1].map(|c| out.iter().skip(c).step_by(2).copied().collect())
}

/// A noise, the same each time, of the whole band.
fn noise(samples: usize) -> Vec<i16> {
    let mut x = 9u32;
    (0..samples)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 18) as i16 - 8_192
        })
        .collect()
}

fn wave(samples: usize, period: f64, most: f64) -> Vec<i16> {
    (0..samples)
        .map(|n| ((n as f64 / period * std::f64::consts::TAU).sin() * most) as i16)
        .collect()
}

fn power(of: &[i16]) -> f64 {
    of.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / of.len() as f64
}

fn db(a: f64, b: f64) -> f64 {
    10.0 * (a / b).log10()
}

/// The treble of a noise: how much it changes from sample to sample.
fn treble(of: &[i16]) -> f64 {
    let steps: Vec<i16> = of.windows(2).map(|w| w[1] / 2 - w[0] / 2).collect();
    power(&steps)
}

/// The noise from `place` for `listening`, once it has settled.
fn from_place(listening: Listening, place: [f32; 3], muffle: u16) -> [Vec<i16>; 2] {
    let mut m = mixer();
    m.choose_listening(Some(listening));
    add(&mut m, 1, 48_000, &noise(24_000));
    let v = Wish {
        muffle,
        strength: 500,
        ..placed(1, 1, place)
    };
    set(&mut m, &[v]);
    take(&mut m, 4_800);
    take(&mut m, 14_400)
}

/// How many samples later the first is than the second, at the most
/// alike.
fn later(a: &[i16], b: &[i16]) -> i32 {
    let alike = |by: i32| -> f64 {
        (100..a.len() as i32 - 100)
            .map(|n| f64::from(a[n as usize]) * f64::from(b[(n - by) as usize]))
            .sum()
    };
    (-50..=50)
        .max_by(|x, y| alike(*x).total_cmp(&alike(*y)))
        .unwrap()
}

/// SPEC-M.3.6, SPEC-11.3.15: in headphones a sound to the right is
/// louder in the right ear and reaches it first, by as much as a head is
/// wide; to the left the other way; and ahead, behind and above are alike
/// in both and not alike each other.
#[test]
fn spec_m_3_6_a_place_is_heard_where_it_is_in_headphones() {
    let hear = |place| from_place(Listening::Headphones, place, 0);
    let [left, right] = hear([1.0, 0.0, 0.0]);
    let louder = db(power(&right), power(&left));
    assert!((8.0..25.0).contains(&louder), "{louder} dB");
    let late = later(&left, &right);
    assert!((25..=36).contains(&late), "{late} samples");
    let mirrored = hear([-1.0, 0.0, 0.0]);
    assert_eq!([&mirrored[1], &mirrored[0]], [&left, &right]);

    let [ahead, behind, above, below] = [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
    ]
    .map(|place| {
        let [left, right] = hear(place);
        assert_eq!(left, right, "{place:?}");
        left
    });
    // Behind is darker than ahead, and below than above.
    assert!(db(treble(&ahead), treble(&behind)) > 3.0);
    let higher = db(treble(&above), treble(&below));
    assert!(higher > 1.0, "{higher} dB");
    // Halfway to the side is between.
    let [l, r] = hear([1.0, 0.0, 1.0]);
    let half = db(power(&r), power(&l));
    assert!(half > 3.0 && half < louder, "{half} dB");
    assert!((12..=25).contains(&later(&l, &r)));
}

/// SPEC-M.3.6: the axes turn with the listener, whatever length they are
/// given in and wherever it stands.
#[test]
fn spec_m_3_6_the_listener_turns() {
    let hear = |head: Head, place| {
        let mut m = mixer();
        m.choose_listening(Some(Listening::Headphones));
        add(&mut m, 1, 48_000, &noise(9_600));
        assert!(m.scene(TAB, &list(head, &[placed(1, 1, place)])));
        take(&mut m, 9_600)
    };
    let plain = hear(head(), [2.0, 0.0, 0.0]);
    // Facing +x, what is at −z is to the right.
    let turned = Head {
        at: [10.0, 4.0, 5.0],
        forward: [4.0, 0.0, 0.0],
        up: [0.0, 0.5, 0.0],
        ..head()
    };
    assert_eq!(hear(turned, [10.0, 4.0, 3.0]), plain);
    // Lying down, on the left side: what was above is to the right.
    let lying = Head {
        up: [-1.0, 0.0, 0.0],
        ..head()
    };
    assert_eq!(hear(lying, [0.0, 2.0, 0.0]), plain);
}

/// SPEC-M.3.6, SPEC-11.3.15: between speakers a place is a difference in
/// strength and not in time, as strong in all wherever it is.
#[test]
fn spec_m_3_6_a_place_is_heard_where_it_is_between_speakers() {
    let hear = |place| from_place(Listening::Speakers, place, 0);
    let [left, right] = hear([1.0, 0.0, 0.0]);
    let aside = db(power(&right), power(&left));
    assert!(
        (11.0..13.0).contains(&aside),
        "never in one ear alone: {aside}"
    );
    let [l, r] = hear([0.5, 0.0, 0.5]);
    assert_eq!(later(&l, &r), 0);
    let ahead = hear([0.0, 0.0, 1.0]);
    assert_eq!(ahead[0], ahead[1]);
    let all = |o: &[Vec<i16>; 2]| power(&o[0]) + power(&o[1]);
    assert!(db(all(&[l, r]), all(&[left, right])).abs() < 0.3);
    let behind = hear([0.0, 0.0, -1.0]);
    assert!(db(treble(&ahead[0]), treble(&behind[0])) > 1.0);
}

/// SPEC-M.3.6: as strong as it is within `near`, weaker further off, and
/// silent from `far`; and a wall takes the treble first.
#[test]
fn spec_m_3_6_a_distance_and_a_wall_are_heard() {
    for listening in [Listening::Speakers, Listening::Headphones] {
        let hear = |z| power(&from_place(listening, [0.0, 0.0, z], 0)[0]);
        let near = hear(1.0);
        assert!(db(near, hear(0.6)).abs() < 0.5);
        let falls = [2.0, 4.0, 8.0].map(|z| db(near, hear(z)));
        for (fell, want) in falls.iter().zip([6.0, 12.0, 18.0]) {
            assert!(
                (want - 0.5..want + 1.5).contains(fell),
                "{listening:?} {falls:?}"
            );
        }
        assert!(db(near, hear(90.0)) > 45.0);
        assert_eq!(hear(100.0), 0.0);
        // Nor does it reach the echo.
        let mut m = mixer();
        m.choose_listening(Some(listening));
        add(&mut m, 1, 48_000, &noise(9_600));
        let far = Wish {
            echo: 1_000,
            ..placed(1, 1, [0.0, 0.0, 100.0])
        };
        let echoes = Head {
            decay: 1_000,
            ..head()
        };
        assert!(m.scene(TAB, &list(echoes, &[far])));
        assert_eq!(power(&take(&mut m, 9_600)[0]), 0.0);
        // Also when it was heard, and went there.
        add(&mut m, 2, 48_000, &noise(480_000));
        let goes = |z| Wish {
            echo: 1_000,
            ..placed(2, 2, [0.0, 0.0, z])
        };
        assert!(m.scene(TAB, &list(echoes, &[goes(1.0)])));
        assert!(power(&take(&mut m, 9_600)[0]) > 0.0);
        assert!(m.scene(TAB, &list(echoes, &[goes(100.0)])));
        take(&mut m, 240_000);
        assert_eq!(power(&take(&mut m, 9_600)[0]), 0.0);

        let open = &from_place(listening, [0.0, 0.0, 1.0], 0)[0];
        let wall = &from_place(listening, [0.0, 0.0, 1.0], 700)[0];
        assert!(db(treble(open), treble(wall)) > 20.0);
        assert!(db(power(open), power(wall)) > 6.0);
    }
}

/// In the middle of the head there is no direction, and no jump on the
/// way through it.
#[test]
fn a_voice_through_the_head_does_not_jump() {
    let mut m = mixer();
    m.choose_listening(Some(Listening::Headphones));
    add(&mut m, 1, 48_000, &wave(96_000, 100.0, 12_000.0));
    let mut all = Vec::new();
    for k in 0..60 {
        let x = (k as f32 - 30.0) * 0.05;
        set(&mut m, &[placed(1, 1, [x, 0.0, 0.0])]);
        all.extend(take(&mut m, 800)[0].clone());
    }
    assert_smooth(&all[480..], 100.0);
    let [l, r] = from_place(Listening::Headphones, [0.0; 3], 0);
    assert_eq!(l, r);
}

/// No sample of a wave of `period` samples bends more than such a wave of
/// its strength does, with some to spare: a click bends many times more.
fn assert_smooth(of: &[i16], period: f64) {
    let most = of.iter().map(|v| f64::from(*v).abs()).fold(0.0, f64::max);
    let turn = std::f64::consts::TAU / period;
    let bend = of
        .windows(3)
        .enumerate()
        .map(|(n, w)| {
            let bend = f64::from(w[0]) - 2.0 * f64::from(w[1]) + f64::from(w[2]);
            (bend.abs() as i64, n)
        })
        .max()
        .unwrap();
    let limit = most * turn * turn * 2.5 + 4.0;
    assert!((bend.0 as f64) < limit, "{bend:?} over {limit}");
}

/// SPEC-M.3.3: what changes glides, and what goes away goes out: nothing
/// clicks.
#[test]
fn spec_m_3_3_a_change_is_heard_without_a_click() {
    let changes: [fn(&mut Wish); 8] = [
        |v| v.strength = 100,
        |v| v.strength = 0,
        |v| v.pitch = 1_400,
        |v| v.muffle = 1_000,
        |v| (v.key, v.strength) = (9, 0),
        |v| v.place[0] = 1.0,
        |v| *v = placed(1, 1, [3.0, 0.0, 0.0]),
        |v| v.until = 4_801,
    ];
    for listening in [Listening::Speakers, Listening::Headphones] {
        for (k, change) in changes.iter().enumerate() {
            let mut m = mixer();
            m.choose_listening(Some(listening));
            add(&mut m, 1, 48_000, &wave(48_000, 120.0, 20_000.0));
            let mut v = voice(1, 1);
            set(&mut m, &[v]);
            let mut all = take(&mut m, 4_800);
            change(&mut v);
            set(&mut m, &[v]);
            let after = take(&mut m, 9_600);
            assert_ne!(all[0][..4_800], after[0][..4_800], "{k}");
            for (all, after) in all.iter_mut().zip(after) {
                all.extend(after);
                assert_smooth(all, 85.0);
            }
        }
    }
}

/// SPEC-M.3.1, SPEC-M.3.3: a list holds until the next one, and a voice
/// that stays goes on where it is; one with another sound is a new one.
#[test]
fn spec_m_3_3_a_voice_is_the_same_while_its_key_is_there() {
    let pcm = noise(20_000);
    let mut m = mixer();
    add(&mut m, 1, 48_000, &pcm);
    add(&mut m, 2, 48_000, &pcm);
    set(&mut m, &[voice(5, 1)]);
    let first = take(&mut m, 2_400);
    // What it was told of its beginning is not read again.
    let same = Wish {
        from: 7_000,
        after: 3,
        at: 9,
        ..voice(5, 1)
    };
    set(&mut m, &[voice(6, 2), same]);
    set(&mut m, &[same]);
    let second = take(&mut m, 2_400);
    for (n, s) in first[0].iter().chain(&second[0]).enumerate() {
        assert_eq!(*s, pcm[n] / 2, "{n}");
    }
    // Another sound: from its first sample, over what is left of the
    // other.
    set(&mut m, &[voice(5, 2)]);
    take(&mut m, 1_200);
    let anew = take(&mut m, 1_200);
    for (n, s) in anew[0].iter().enumerate() {
        assert_eq!(*s, pcm[1_200 + n] / 2, "{n}");
    }
    // Over, and silent until its key has been gone.
    take(&mut m, 20_160);
    set(&mut m, &[voice(5, 2)]);
    assert!(!m.sounding(TAB));
    set(&mut m, &[]);
    set(&mut m, &[voice(5, 2)]);
    assert!(m.sounding(TAB));
    assert_eq!(take(&mut m, 1)[0][0], pcm[0] / 2);
}

/// SPEC-M.3.3: voices that begin with the same list begin at the same
/// sample and stay together, whatever is heard of them on the way.
#[test]
fn spec_m_3_3_layers_go_together() {
    let pcm = wave(40_000, 97.0, 9_000.0);
    let against: Vec<i16> = pcm.iter().map(|s| -s).collect();
    let mut m = mixer();
    add(&mut m, 1, 44_100, &pcm);
    add(&mut m, 2, 44_100, &against);
    let layers = |a, b, pitch| {
        [
            Wish {
                strength: a,
                pitch,
                ..voice(1, 1)
            },
            Wish {
                strength: b,
                pitch,
                ..voice(2, 2)
            },
        ]
    };
    set(&mut m, &layers(500, 500, 1_000));
    assert!(take(&mut m, 4_800)[0].iter().all(|s| s.abs() <= 1));
    // One is silent for a while and its pitch goes with the other's.
    set(&mut m, &layers(500, 0, 1_300));
    take(&mut m, 7_000);
    set(&mut m, &layers(500, 500, 900));
    take(&mut m, 9_000);
    assert!(take(&mut m, 4_800)[0].iter().all(|s| s.abs() <= 1));
}

/// SPEC-M.3.4: a loop is joined to the sample, `until` ends it, and an
/// ended loop plays out.
#[test]
fn spec_m_3_4_a_loop_is_joined_to_the_sample() {
    // A whole number of waves: the join cannot be seen.
    let pcm = wave(96, 96.0, 16_000.0).repeat(50);
    let mut m = mixer();
    add(&mut m, 1, 48_000, &pcm);
    let round = Wish {
        loop_from: 960,
        loop_to: 1_920,
        ..voice(1, 1)
    };
    set(&mut m, &[round]);
    let got = take(&mut m, 30_000);
    for (n, s) in got[0].iter().enumerate() {
        assert_eq!(*s, pcm[n % 96] / 2, "{n}");
    }
    // At a frame that is 1 200 in the sound: out of the loop, to the end.
    set(&mut m, &[voice(1, 1)]);
    let place = 960 + (30_000 - 960) % 960;
    let rest = take(&mut m, 6_000);
    let end = 4_800 - place;
    assert!(power(&rest[0][end - 96..end]) > 1e6);
    assert!(rest[0][end..].iter().all(|s| *s == 0), "it ends there");
    assert!(!m.sounding(TAB));

    // `until` within the loop: where it next comes there.
    set(&mut m, &[]);
    set(&mut m, &[round]);
    take(&mut m, 1_500);
    let until = Wish {
        until: 1_200,
        ..round
    };
    set(&mut m, &[until]);
    let rest = take(&mut m, 2_400);
    let end = 1_920 + (1_200 - 960) - 1_500;
    assert!(power(&rest[0][end - 96..end]) > 1e6);
    assert!(rest[0][end + 245..].iter().all(|s| *s == 0));
}

/// SPEC-M.3.5: a voice after another begins at the frame the other comes
/// to its sample, around the loop too, and two halves of a recording are
/// the whole of it.
#[test]
fn spec_m_3_5_a_voice_after_another_is_joined_to_the_sample() {
    let pcm = noise(24_000);
    for (cut, rate) in [(10_000u32, 48_000), (10_007, 48_000), (9_001, 44_100)] {
        let mut whole = mixer();
        add(&mut whole, 1, rate, &pcm);
        set(&mut whole, &[voice(1, 1)]);
        let want = take(&mut whole, 24_000);
        let mut m = mixer();
        add(&mut m, 1, rate, &pcm);
        let first = Wish {
            until: cut,
            ..voice(1, 1)
        };
        let second = Wish {
            after: 1,
            at: cut,
            from: cut,
            ..voice(2, 1)
        };
        // The one that waits is the first of the list: the order is
        // nothing.
        set(&mut m, &[second, first]);
        let got = take(&mut m, 24_000);
        for (n, (g, w)) in got[0].iter().zip(&want[0]).enumerate() {
            assert!((g - w).abs() <= 1, "{cut} at {rate}: {n}: {g} {w}");
        }
    }

    // Around a loop: at its sample 100, the next time it comes there.
    let mut m = mixer();
    add(&mut m, 1, 48_000, &[0; 5_000]);
    add(&mut m, 2, 48_000, &[20_000; 500]);
    let round = Wish {
        loop_from: 50,
        loop_to: 1_000,
        ..voice(1, 1)
    };
    set(&mut m, &[round]);
    take(&mut m, 480);
    let next = Wish {
        after: 1,
        at: 100,
        ..voice(2, 2)
    };
    set(&mut m, &[round, next]);
    let got = take(&mut m, 960);
    let begins = got[0].iter().position(|s| *s != 0);
    assert_eq!(begins, Some(1_000 + 50 - 480));

    // The end of the loop is where it goes round, and where the voice ends
    // when that is its `until`.
    for until in [0, 1_000] {
        let mut m = mixer();
        add(&mut m, 1, 48_000, &[0; 5_000]);
        add(&mut m, 2, 48_000, &[20_000; 500]);
        let next = Wish { at: 1_000, ..next };
        set(&mut m, &[Wish { until, ..round }, next]);
        let got = take(&mut m, 2_400);
        assert_eq!(got[0].iter().position(|s| *s != 0), Some(1_000));
        assert_eq!(m.sounding(TAB), until == 0, "until {until}");
    }
}

/// SPEC-M.3.5: after a voice that has ended, that ends first or that is
/// not there; after one that itself waits; and never in a ring.
#[test]
fn spec_m_3_5_who_waits_for_what() {
    let click = [30_000i16; 1];
    let begins = |voices: &[Wish], before: &[Wish]| {
        let mut m = mixer();
        add(&mut m, 1, 48_000, &[0; 700]);
        add(&mut m, 2, 48_000, &click);
        if !before.is_empty() {
            set(&mut m, before);
            take(&mut m, 960);
        }
        set(&mut m, voices);
        let got = take(&mut m, 2_400);
        got[0].iter().position(|s| *s != 0)
    };
    let after = |key, sound, after, at| Wish {
        after,
        at,
        ..voice(key, sound)
    };
    let long = voice(1, 1);
    assert_eq!(begins(&[after(2, 2, 9, 100)], &[]), Some(0), "nobody");
    assert_eq!(begins(&[long, after(2, 2, 1, 100)], &[]), Some(100));
    assert_eq!(begins(&[long, after(2, 2, 1, 5_000)], &[]), Some(700));
    assert_eq!(begins(&[long, after(2, 2, 1, 5)], &[long]), Some(0), "over");
    // A chain within one block, backwards in the list.
    let chain = [
        after(4, 2, 3, 30),
        after(3, 1, 2, 20),
        after(2, 1, 1, 10),
        long,
    ];
    assert_eq!(begins(&chain, &[]), Some(60));
    assert_eq!(
        begins(
            &[after(1, 1, 3, 0), after(2, 2, 1, 0), after(3, 1, 1, 0)],
            &[]
        ),
        None
    );
}

/// SPEC-M.3.5, SPEC-11.3.6: what never begins does not hold the output
/// open: a ring, and what waits for a place its voice never comes to.
#[test]
fn spec_m_3_5_what_never_begins_is_not_waited_for() {
    let after = |key, after, at| Wish {
        after,
        at,
        ..voice(key, 1)
    };
    // A silent voice that goes round from 200 for good, already past 100.
    let round = Wish {
        strength: 0,
        from: 150,
        loop_from: 200,
        loop_to: 700,
        ..voice(1, 1)
    };
    let ring = [after(1, 3, 0), after(2, 1, 0), after(3, 1, 0)];
    for (voices, comes) in [
        (&ring[..], false),
        (&[round, after(2, 1, 100), after(3, 2, 5)], false),
        (&[round, after(2, 1, 300), after(3, 2, 5)], true),
        (&[after(3, 2, 5), after(2, 1, 300), round], true),
    ] {
        let mut m = mixer();
        add(&mut m, 1, 48_000, &[1_000; 9_600]);
        set(&mut m, voices);
        assert_eq!(m.busy(), comes, "{voices:?}");
        let got = take(&mut m, 4_800);
        assert_eq!(power(&got[0]) > 0.0, comes, "{voices:?}");
    }
}

/// SPEC-M.3.4: a voice past its loop goes on to the end, however near
/// past it is.
#[test]
fn spec_m_3_4_a_voice_past_its_loop_goes_to_the_end() {
    let pcm = wave(4_000, 111.0, 9_000.0);
    let heard = [(0, 0), (100, 2_000)].map(|(loop_from, loop_to)| {
        let mut m = mixer();
        add(&mut m, 1, 48_000, &pcm);
        let v = Wish {
            from: 2_002,
            loop_from,
            loop_to,
            ..voice(1, 1)
        };
        set(&mut m, &[v]);
        take(&mut m, 2_400)
    });
    assert!(power(&heard[0][0]) > 0.0 && heard[0] == heard[1]);
}

/// SPEC-11.3.15: a block goes through no more of the files than its
/// bound, where voices begin and where their loops do, whatever the page
/// asks; and those that wait are heard when their turn comes.
#[test]
fn spec_11_3_15_a_block_looks_up_few_far_places() {
    use crate::qoa::tests::{encode, DECODED};
    let file = encode(&wave(48_000, 111.0, 9_000.0), 1, 48_000);
    let start = || {
        let mut m = mixer();
        m.set_files(TAB, files([(1, &file[..])].into_iter()));
        assert!(m.open_file(TAB, 1, 1));
        m
    };
    // What 64 voices at four times the pitch read in a block, and the
    // most that eight far places are.
    let most = 64 * (4 * BLOCK + 80) / 20 + MOST_SOUGHT * 256;
    let mut m = start();
    for block in 0..60u32 {
        let voices: Vec<Wish> = (0..64)
            .map(|k| Wish {
                pitch: 4_000,
                from: 5_120 + 8 * k,
                loop_from: 5_000 - block,
                loop_to: 5_800 + k,
                ..voice(1 + k + 64 * (block % 3), 1)
            })
            .collect();
        DECODED.with(|n| n.set(0));
        set(&mut m, &voices);
        take(&mut m, BLOCK);
        let decoded = DECODED.with(|n| n.get());
        assert!(decoded <= most, "{decoded} slices of {most}");
    }
    // Layers begun together go round together, all of them, and nothing
    // is missing where they do.
    let layers = |n: u32| -> Vec<Wish> {
        (1..=n)
            .map(|k| Wish {
                strength: (640 / n) as u16,
                loop_from: 5_000,
                loop_to: 12_000,
                ..voice(k, 1)
            })
            .collect()
    };
    let [mut many, mut one] = [start(), start()];
    set(&mut many, &layers(64));
    set(&mut one, &layers(1));
    let (many, one) = (take(&mut many, 24_000), take(&mut one, 24_000));
    let off = |(a, b): (&i16, &i16)| (i32::from(*a) - i32::from(*b)).abs();
    let most = many[0].iter().zip(&one[0]).map(off).max();
    assert!(power(&one[0]) > 0.0 && most <= Some(1), "{most:?}");
}

/// SPEC-M.3.7: the 64 of the highest priority are heard, then the
/// strongest where the listener is; the others go on and are heard when
/// there is room.
#[test]
fn spec_m_3_7_the_64_that_matter_are_heard() {
    let mut m = mixer();
    add(&mut m, 1, 48_000, &[0; 9_000]);
    add(&mut m, 2, 48_000, &wave(48_000, 64.0, 10_000.0));
    let crowd = |priority, n: u32| -> Vec<Wish> {
        (0..n)
            .map(|k| Wish {
                priority,
                ..voice(100 + k, 1)
            })
            .collect()
    };
    let one = |priority, strength| Wish {
        priority,
        strength,
        ..voice(1, 2)
    };
    let mut heard = |one: Wish, crowd: &[Wish]| {
        set(&mut m, &[]);
        take(&mut m, 4_800);
        set(&mut m, &[crowd, &[one]].concat());
        power(&take(&mut m, 960)[0]) > 0.0
    };
    assert!(heard(one(0, 10), &crowd(200, 63)));
    assert!(!heard(one(0, 1_000), &crowd(1, 64)));
    assert!(heard(one(2, 10), &crowd(1, 200)));
    assert!(!heard(one(1, 10), &crowd(1, 64)));
    // Unheard, it goes on: when the others are gone it is where it is.
    set(&mut m, &[]);
    take(&mut m, 4_800);
    set(&mut m, &[&crowd(1, 64)[..], &[one(0, 1_000)]].concat());
    assert!(m.sounding(TAB));
    assert_eq!(power(&take(&mut m, 4_800)[0]), 0.0);
    set(&mut m, &[one(0, 1_000)]);
    take(&mut m, 480);
    let mut alone = mixer();
    add(&mut alone, 2, 48_000, &wave(48_000, 64.0, 10_000.0));
    set(&mut alone, &[one(0, 1_000)]);
    take(&mut alone, 5_280);
    assert_eq!(take(&mut m, 480), take(&mut alone, 480));
}

/// SPEC-M.3.7: a list goes on unheard while its tab is not heard, is
/// muted, or nothing takes the mix, and is then heard where it is. Its
/// page's plays are cut off as they always were.
#[test]
fn spec_m_3_7_a_list_goes_on_unheard() {
    let tune = wave(90_000, 111.0, 12_000.0);
    let start = || {
        let mut m = mixer();
        add(&mut m, 1, 32_000, &tune);
        let v = Wish {
            loop_from: 10,
            loop_to: 85_000,
            ..voice(1, 1)
        };
        set(&mut m, &[v]);
        take(&mut m, 4_800);
        m
    };
    let mut whole = start();
    take(&mut whole, 480_000);
    let want = take(&mut whole, 480);
    let ways: [fn(&mut Mixer); 4] = [
        |m| {
            m.set_audible(None);
            assert!(m.sounding(TAB), "it still does");
            take(m, 479_520);
            m.set_audible(Some(TAB));
        },
        |m| {
            m.set_muted(TAB, true);
            take(m, 200_000);
            m.skip(279_520);
            m.set_muted(TAB, false);
        },
        |m| m.skip(479_520),
        |m| {
            m.set_audible(Some(7));
            m.skip(400_000);
            m.skip(79_520);
            m.set_audible(Some(TAB));
        },
    ];
    for (k, way) in ways.iter().enumerate() {
        let mut m = start();
        way(&mut m);
        take(&mut m, 480);
        assert_eq!(take(&mut m, 480), want, "{k}");
    }

    // Muted, the mix is silent when it has gone out, and is not needed.
    let mut m = start();
    m.set_muted(TAB, true);
    take(&mut m, 1_200);
    assert_eq!(power(&take(&mut m, 4_800)[0]), 0.0);
    assert!(!m.busy() && m.sounding(TAB));
    // Forgotten, there is nothing left of it.
    let mut m = start();
    let mut all = take(&mut m, 480);
    m.forget(TAB);
    let after = take(&mut m, 2_400);
    all[0].extend(&after[0]);
    assert_smooth(&all[0], 160.0);
    assert!(!m.busy() && !m.sounding(TAB) && !m.going(TAB));
    assert_eq!(m.held(TAB), (0, 0));
}

/// SPEC-M.3.7, SPEC-F.2.3: a dropped sound's voices go out, and are gone
/// from the list: who waits for one begins.
#[test]
fn spec_m_3_7_a_dropped_sound_is_gone_from_the_list() {
    let mut m = mixer();
    add(&mut m, 1, 48_000, &wave(48_000, 100.0, 10_000.0));
    add(&mut m, 2, 48_000, &[9_000; 4_800]);
    let waits = Wish {
        after: 1,
        at: 40_000,
        ..voice(2, 2)
    };
    set(&mut m, &[voice(1, 1), waits]);
    let mut all = take(&mut m, 480)[0].clone();
    m.drop_sound(TAB, 2);
    m.drop_sound(TAB, 1);
    all.extend(take(&mut m, 2_160)[0].clone());
    assert_smooth(&all, 100.0);
    assert!(!m.busy());
    add(&mut m, 1, 48_000, &[0; 48_000]);
    add(&mut m, 2, 48_000, &[9_000; 4_800]);
    set(&mut m, &[]);
    set(&mut m, &[voice(1, 1), waits]);
    take(&mut m, 480);
    m.drop_sound(TAB, 1);
    assert_eq!(take(&mut m, 1)[0][0], 4_500);
}

/// SPEC-M.3.9: a voice whose sound is not there, or does not have its
/// samples, is silent, and the others are heard. Bytes that are no list
/// change nothing.
#[test]
fn spec_m_3_9_what_does_not_fit_is_silent() {
    let mut m = mixer();
    add(&mut m, 1, 48_000, &[8_000; 1_000]);
    let past = Wish {
        from: 1_000,
        ..voice(2, 1)
    };
    set(&mut m, &[voice(9, 7), past, voice(1, 1)]);
    assert!(take(&mut m, 480)[0] == [4_000; 480]);
    assert!(!m.scene(TAB, &[0; 40]));
    assert!(!m.scene(TAB, &list(head(), &[voice(1, 1); 2])));
    assert!(take(&mut m, 240)[0] == [4_000; 240]);
}

/// SPEC-M.2.1, SPEC-M.3.9: a file of the package is a sound by its
/// resource, in two channels, and counts among the 256.
#[test]
fn spec_m_2_1_a_file_is_heard_in_its_channels() {
    let pcm: Vec<i16> = (0..12_000)
        .map(|k| if k % 2 == 0 { 6_000 } else { -2_000 })
        .collect();
    let file = crate::qoa::tests::encode(&pcm, 2, 48_000);
    let mut m = mixer();
    m.set_files(TAB, files([(3, &file[..]), (4, &file[1..])].into_iter()));
    assert!(!m.open_file(TAB, 1, 4) && !m.open_file(TAB, 1, 9) && !m.open_file(TAB, 0, 3));
    assert!(!m.open_file(2, 1, 3), "another tab's");
    assert!(m.open_file(TAB, 1, 3));
    assert!(!m.open_file(TAB, 1, 3) && !m.add(TAB, 1, 48_000, &[0; 2]));
    assert_eq!(m.held(TAB), (1, 0));
    set(&mut m, &[voice(1, 1)]);
    take(&mut m, 480);
    let got = take(&mut m, 480);
    assert!(
        got[0].iter().all(|s| (s - 3_000).abs() < 60),
        "{:?}",
        &got[0][..9]
    );
    assert!(got[1].iter().all(|s| (s + 1_000).abs() < 60));
    // All the way to the left, the right is silent.
    let left = Wish {
        place: [-1.0, 0.0, 0.0],
        ..voice(1, 1)
    };
    set(&mut m, &[left]);
    take(&mut m, 9_600);
    assert!(take(&mut m, 480)[1] == [0; 480]);
    for id in 2..=256 {
        assert!(m.open_file(TAB, id, 3));
    }
    assert!(!m.open_file(TAB, 257, 3) && !m.add(TAB, 257, 48_000, &[0; 2]));
}

/// SPEC-M.3.1: the echo goes on when its sound is over, and ends.
#[test]
fn spec_m_3_1_an_echo_is_heard_after_its_sound() {
    let mut m = mixer();
    add(&mut m, 1, 48_000, &noise(2_400));
    let v = Wish {
        echo: 1_000,
        ..placed(1, 1, [0.0, 0.0, 2.0])
    };
    let echoes = Head {
        decay: 800,
        damp: 300,
        ..head()
    };
    assert!(m.scene(TAB, &list(echoes, &[v])));
    take(&mut m, 4_800);
    assert!(!m.sounding(TAB) && m.busy());
    let early = power(&take(&mut m, 4_800)[0]);
    take(&mut m, 9_600);
    let late = power(&take(&mut m, 4_800)[0]);
    assert!(early > 100.0 && db(early, late) > 15.0, "{early} {late}");
    let more = (0..100).take_while(|_| {
        take(&mut m, 4_800);
        m.busy()
    });
    let more = more.count();
    assert!((5..30).contains(&more), "{more} tenths of a second");
}

/// Many voices of every kind that change all the time, the same each run.
fn storm(m: &mut Mixer, seed: u32, lists: usize, mut taken: impl FnMut(&mut Mixer)) {
    let mut x = seed;
    let mut next = move |n: u32| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x % n
    };
    let pcm = noise(20_000);
    add(m, 1, 48_000, &pcm);
    add(m, 2, 22_050, &wave(9_000, 40.0, 30_000.0));
    let stereo = crate::qoa::tests::encode(&pcm, 2, 44_100);
    let mono = crate::qoa::tests::encode(&pcm, 1, 48_000);
    m.set_files(TAB, files([(1, &stereo[..]), (2, &mono[..])].into_iter()));
    assert!(m.open_file(TAB, 3, 1) && m.open_file(TAB, 4, 2));
    for _ in 0..lists {
        let mut keys = std::collections::BTreeSet::new();
        let voices: Vec<Wish> = (0..next(120))
            .filter_map(|_| {
                let key = 1 + next(150);
                if !keys.insert(key) {
                    return None;
                }
                let sound = 1 + key % 4;
                let place = [0; 3].map(|_| (next(4_000) as f32 - 2_000.0) * 0.01);
                let mut v = if key % 3 == 0 && sound != 3 {
                    placed(key, sound, place)
                } else {
                    voice(key, sound)
                };
                v.after = next(4) * next(150);
                if v.after == key {
                    v.after = 0;
                }
                v.at = if v.after == 0 { 0 } else { next(9_000) };
                v.from = next(2) * next(8_000);
                v.until = next(2) * next(9_000);
                if next(2) == 0 {
                    v.loop_from = next(8_900);
                    v.loop_to = v.loop_from + 64 + next(36);
                }
                v.strength = next(1_001) as u16;
                v.pitch = (250 + next(3_751)) as u16;
                v.muffle = (next(3) * next(501)) as u16;
                v.echo = (next(2) * next(1_001)) as u16;
                v.priority = next(3) as u8;
                Some(v)
            })
            .collect();
        let head = Head {
            at: [0; 3].map(|_| next(100) as f32 * 0.1),
            forward: [1.0, 0.1, next(100) as f32 - 50.0],
            decay: (next(2) * next(10_001)) as u16,
            damp: next(1_001) as u16,
            ..head()
        };
        assert!(m.scene(TAB, &list(head, &voices)));
        taken(m);
    }
}

/// SPEC-11.3.6, SPEC-11.3.15: the same lists are the same bits, in
/// however many pieces the mix is taken, and the bits are these on every
/// machine.
#[test]
fn spec_11_3_15_the_same_lists_are_the_same_bits() {
    let hear = |piece: usize, listening| {
        let mut m = mixer();
        m.choose_listening(Some(listening));
        let mut all = Vec::new();
        storm(&mut m, 77, 40, |m| {
            let mut left = 1_200;
            while left > 0 {
                let n = piece.min(left);
                let mut out = vec![0; 2 * n];
                m.mix(&mut out);
                all.extend(out);
                left -= n;
            }
        });
        all
    };
    let print = |of: &[i16]| {
        // FNV-1a.
        of.iter()
            .flat_map(|s| s.to_le_bytes())
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            })
    };
    for (listening, want) in [
        (Listening::Speakers, 0x2c3f_83b0_d86a_7114u64),
        (Listening::Headphones, 0xda71_7802_80ad_ca04),
    ] {
        let whole = hear(1_200, listening);
        assert!(power(&whole) > 1e5);
        for piece in [1, 7, 240, 441] {
            assert!(hear(piece, listening) == whole, "in pieces of {piece}");
        }
        assert_eq!(print(&whole), want, "{listening:?}: {:#x}", print(&whole));
    }
}

/// SPEC-F.2.7, SPEC-11.3.6: whatever a page asks, the sum is held to the
/// client's own loudness and is a number.
#[test]
fn spec_m_3_8_no_list_is_louder_than_the_client() {
    for listening in [Listening::Speakers, Listening::Headphones] {
        let mut m = mixer();
        m.choose_listening(Some(listening));
        add(&mut m, 1, 8_000, &[i16::MIN; 4_000]);
        let voices: Vec<Wish> = (1..=256)
            .map(|k| Wish {
                echo: 1_000,
                near: 1_000_000.0,
                far: vy_abi::scene::MOST,
                loop_to: 4_000,
                ..placed(k, 1, [1.0, 0.0, 0.0])
            })
            .collect();
        let echoes = Head {
            decay: 10_000,
            ..head()
        };
        assert!(m.scene(TAB, &list(echoes, &voices)));
        let got = take(&mut m, 96_000);
        assert!(got.iter().flatten().all(|s| (-16_384..=16_384).contains(s)));
        assert!(got.iter().any(|side| side.iter().any(|s| *s < -14_000)));
        // Another tab is shown: what was turned down goes out so, and the
        // new one is as loud as it is.
        m.set_audible(Some(2));
        let one = i16::to_le_bytes(12_000).repeat(4_800);
        assert!(m.add(2, 1, 48_000, &one) && m.scene(2, &list(head(), &[voice(1, 1)])));
        take(&mut m, 1_920);
        assert!(take(&mut m, 480)[0].iter().all(|s| *s == 6_000));
    }
}

/// What a second of lists costs, for the measures in the notes:
/// `cargo test --release -p vy-audio -- --ignored --nocapture cost`.
#[test]
#[ignore = "a measure, not a test"]
fn cost_of_a_second() {
    let pcm = noise(48_000);
    let stereo: Vec<i16> = pcm.iter().chain(&pcm).copied().collect();
    let run = |name: &str, listening, change: fn(&mut Wish, u32)| {
        let mut m = mixer();
        m.choose_listening(Some(listening));
        add(&mut m, 1, 48_000, &pcm);
        add(&mut m, 2, 24_000, &pcm);
        let files = [(1, &stereo[..], 2), (2, &pcm[..], 1)]
            .map(|(id, pcm, c)| (id, crate::qoa::tests::encode(pcm, c, 48_000)));
        m.set_files(TAB, crate::files(files.iter().map(|(id, f)| (*id, &f[..]))));
        assert!(m.open_file(TAB, 3, 1) && m.open_file(TAB, 4, 2));
        let mut spent = std::time::Duration::ZERO;
        let mut worst = spent;
        for frame in 0..180u32 {
            let voices: Vec<Wish> = (0..64)
                .map(|k| {
                    let t = (frame + 40 * k) as f32 * 0.03;
                    let mut v = Wish {
                        loop_to: 47_000,
                        ..placed(1 + k, 1, [t.sin() * 5.0, 1.0, t.cos() * 5.0])
                    };
                    change(&mut v, frame);
                    v
                })
                .collect();
            let bytes = list(
                Head {
                    decay: 1_500,
                    ..head()
                },
                &voices,
            );
            let began = std::time::Instant::now();
            assert!(m.scene(TAB, &bytes));
            take(&mut m, 800);
            let took = began.elapsed();
            spent += took;
            worst = worst.max(took);
        }
        println!(
            "{name:>34}: {:5.2} % of a core, worst frame {:4.0} us",
            spent.as_secs_f64() / 3.0 * 100.0,
            worst.as_secs_f64() * 1e6
        );
    };
    let ears = Listening::Headphones;
    run("64 moving, 48 kHz", ears, |_, _| {});
    run("64 moving, speakers", Listening::Speakers, |_, _| {});
    run("64 moving, 24 kHz", ears, |v, _| v.sound = 2);
    run("64 moving QOA, echo, walls", ears, |v, _| {
        (v.sound, v.echo, v.muffle) = (4, 300, 200);
    });
    run("16 moving", ears, |v, _| {
        if v.key > 16 {
            v.strength = 0;
        }
    });
    run("64 stereo QOA streams", ears, |v, _| {
        *v = Wish {
            sound: 3,
            loop_to: 47_000,
            ..voice(v.key, 3)
        };
    });
    run("64 new, each with a new loop", ears, |v, frame| {
        *v = Wish {
            pitch: 4_000,
            from: 5_128 + v.key,
            loop_from: 5_100 - frame % 50,
            loop_to: 5_900 + 11 * v.key,
            echo: 1_000,
            muffle: 500,
            ..voice(v.key + 64 * (frame % 3), 3)
        };
    });
    run("worst: 64 stereo, pitch 4, new", ears, |v, frame| {
        *v = Wish {
            pitch: 4_000,
            from: 5_000 + 11 * v.key,
            loop_from: 5_000,
            loop_to: 47_000 - frame,
            echo: 1_000,
            muffle: 500,
            ..voice(v.key + 64 * (frame % 3), 3)
        };
    });
}

/// SPEC-11.3.15: what the user has chosen is so whatever the output is;
/// without a choice the output decides, and speakers when it says
/// nothing.
#[test]
fn spec_11_3_15_the_user_chooses_over_the_output() {
    let mut m = mixer();
    assert_eq!(m.listening(), Listening::Speakers);
    m.set_device(Listening::Headphones);
    assert_eq!(m.listening(), Listening::Headphones);
    m.choose_listening(Some(Listening::Speakers));
    m.set_device(Listening::Headphones);
    assert_eq!(m.listening(), Listening::Speakers);
    m.choose_listening(None);
    assert_eq!(m.listening(), Listening::Headphones);
}

/// Music (sound 1), a bang (2), a click of 2 ms (3) and a tone at full
/// strength that goes on (4), with the music already playing.
fn with_music() -> Mixer {
    let mut m = mixer();
    add(&mut m, 1, 48_000, &wave(192_000, 16.0, 3_000.0));
    add(&mut m, 2, 48_000, &wave(9_600, 480.0, 32_000.0));
    add(&mut m, 3, 48_000, &wave(96, 32.0, 32_000.0));
    add(&mut m, 4, 48_000, &wave(192_000, 480.0, 32_000.0));
    assert!(m.play(TAB, 1, 1_000, 1_000, 1_000));
    take(&mut m, 4_800);
    m
}

/// How much of the music there is in the next 10 ms, in dB of what there
/// is when nothing else plays.
fn music(m: &mut Mixer) -> f64 {
    20.0 * (crate::tests::part(&both(m, 480), 3_000.0) / 1_500.0).log10()
}

fn both(m: &mut Mixer, frames: usize) -> Vec<i16> {
    let mut out = vec![0; frames * 2];
    m.mix(&mut out);
    out
}

/// SPEC-11.3.6 (review 0193:1): sounds so short that they are over before
/// the sum is looked at are the loudest all the same.
#[test]
fn spec_11_3_6_short_sounds_do_not_turn_the_music_down() {
    let mut m = with_music();
    (0..6).for_each(|_| assert!(m.play(TAB, 3, 1_000, 1_000, 1_000)));
    let heard: Vec<f64> = (0..20).map(|_| music(&mut m)).collect();
    assert!(heard[1..].iter().all(|db| *db > -3.0), "{heard:.1?}");
}

/// SPEC-11.3.6 (review 0193:2): what goes by unheard leaves nothing
/// turned down.
#[test]
fn spec_11_3_6_nothing_stays_turned_down_after_a_pause() {
    let mut m = with_music();
    assert!(m.play(TAB, 4, 1_000, 1_000, 1_000));
    (0..6).for_each(|_| assert!(m.play(TAB, 2, 1_000, 1_000, 1_000)));
    take(&mut m, 4_800);
    m.skip(4_800);
    let most = both(&mut m, 4_800).iter().map(|s| s.abs()).max().unwrap();
    assert!(most > 15_500, "{most}");
}

/// SPEC-11.3.6 (review 0193:3, 6): a tab is as loud as the user has said
/// from its first sample, after another tab, after silence and after the
/// window had no focus; and what is left of it goes out no louder.
#[test]
fn spec_11_3_6_a_tab_that_is_turned_down_is_never_loud() {
    let loudest = |m: &mut Mixer| both(m, 4_800).iter().map(|s| s.abs()).max().unwrap();
    let mut m = with_music();
    m.set_audible(Some(9));
    m.set_volume(TAB, 10);
    let turned = Wish {
        loop_to: 192_000,
        ..voice(1, 4)
    };
    set(&mut m, &[turned]);
    take(&mut m, 4_800);
    for _ in 0..3 {
        m.set_audible(Some(TAB));
        assert!(m.play(TAB, 2, 1_000, 1_000, 1_000));
        let most = loudest(&mut m);
        assert!((1_000..=1_640).contains(&most), "{most}");
        m.set_audible(None);
        assert!(loudest(&mut m) <= 1_640);
    }
    // Turned down in silence: the same however the mix is taken.
    let taken = |piece: usize| -> Vec<i16> {
        let mut m = mixer();
        add(&mut m, 2, 48_000, &wave(9_600, 480.0, 32_000.0));
        assert!(m.play(TAB, 2, 1_000, 1_000, 1_000));
        take(&mut m, 12_000);
        m.set_volume(TAB, 10);
        (0..240 / piece).for_each(|_| drop(take(&mut m, piece)));
        assert!(m.play(TAB, 2, 1_000, 1_000, 1_000));
        both(&mut m, 2_400)
    };
    assert!(taken(240) == taken(10));
}

/// SPEC-11.3.6 (review 0193:4): what is not heard, the list of another
/// tab or plays the user has silenced, does not count among the loudest.
#[test]
fn spec_11_3_6_what_is_unheard_does_not_hold_the_ceiling_up() {
    for silenced in [false, true] {
        let mut m = mixer();
        add(&mut m, 4, 48_000, &wave(192_000, 480.0, 32_000.0));
        if silenced {
            assert!(m.play(TAB, 4, 1_000, 1_000, 1_000));
        } else {
            set(&mut m, &[voice(1, 4)]);
        }
        take(&mut m, 4_800);
        let other = 9;
        for (id, period, most) in [(1, 16.0, 1_000.0), (2, 480.0, 6_000.0)] {
            let pcm = wave(96_000, period, most);
            let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
            assert!(m.add(other, id, 48_000, &bytes));
        }
        if silenced {
            m.set_muted(TAB, true);
        }
        m.set_audible(Some(other));
        assert!(m.play(other, 1, 1_000, 1_000, 1_000));
        (0..24).for_each(|_| assert!(m.play(other, 2, 1_000, 1_000, 1_000)));
        take(&mut m, 4_800);
        let heard: Vec<f64> = (0..20).map(|_| music(&mut m)).collect();
        // A third as strong as the music that is measured against.
        assert!(heard.iter().all(|db| *db > -11.0), "{heard:.1?}");
    }
}

/// SPEC-11.3.6 (review 0193:5): the echo of what was loud gives way as
/// the loud itself does.
#[test]
fn spec_11_3_6_a_loud_echo_gives_way_too() {
    let mut m = with_music();
    let voices: Vec<Wish> = (1..=6)
        .map(|key| Wish {
            echo: 1_000,
            ..voice(key, 2)
        })
        .collect();
    let head = Head {
        decay: 4_000,
        ..head()
    };
    assert!(m.scene(TAB, &list(head, &voices)));
    let heard: Vec<f64> = (0..60).map(|_| music(&mut m)).collect();
    assert!(heard[1..].iter().all(|db| *db > -5.0), "{heard:.1?}");
}

/// SPEC-11.3.6: a play that begins while the others give way does so
/// from its first sample.
#[test]
fn spec_11_3_6_a_new_sound_begins_under_the_ceiling() {
    let mut m = with_music();
    (0..8).for_each(|_| assert!(m.play(TAB, 4, 1_000, 1_000, 1_000)));
    take(&mut m, 9_600);
    let at = m.voices[1].gives.gain;
    assert!(at < 0.2, "{at}");
    assert!(m.play(TAB, 4, 1_000, 1_000, 1_000));
    take(&mut m, 1);
    let new = m.voices.last().unwrap();
    assert!(new.gain(0) < 1.0 && new.to < 1.0, "{}", new.gain(0));
}

/// SPEC-11.3.15: whether anything heard has a place, and whether how the
/// user listens is known.
#[test]
fn spec_11_3_15_the_client_knows_when_places_matter() {
    let mut m = mixer();
    add(&mut m, 1, 48_000, &noise(9_600));
    set(&mut m, &[voice(1, 1)]);
    assert!(!m.has_places(TAB) && !m.is_chosen());
    set(&mut m, &[voice(1, 1), placed(2, 1, [1.0, 0.0, 0.0])]);
    assert!(m.has_places(TAB) && !m.has_places(9));
    m.set_device(Listening::Headphones);
    assert!(m.is_chosen());
    m.set_device(Listening::Speakers);
    m.choose_listening(Some(Listening::Speakers));
    assert!(m.is_chosen());
}

/// SPEC-11.3.6 (review 0193:A): a list goes out no louder than it was
/// heard, wherever in a block it is left, on both sides alike in mono, and
/// is as loud as before when it is back at once.
#[test]
fn spec_11_3_6_a_list_goes_out_as_loud_as_it_was() {
    for (at, muted) in (0..130).step_by(13).flat_map(|n| [(n, false), (n, true)]) {
        let mut m = mixer();
        m.choose_listening(Some(Listening::Mono));
        m.set_volume(TAB, 10);
        add(&mut m, 1, 48_000, &wave(48_000, 48.0, 32_000.0));
        let left = Wish {
            place: [-1.0, 0.0, 0.0],
            ..voice(1, 1)
        };
        set(&mut m, &[left]);
        let heard = |m: &mut Mixer, frames| {
            let [l, r] = take(m, frames);
            assert!(l == r, "{at} {muted}: the sides differ");
            l.iter().map(|s| s.abs()).max().unwrap()
        };
        heard(&mut m, 4_800 + at);
        let was = heard(&mut m, 48);
        let mut tell = |on: bool, frames| {
            if muted {
                m.set_muted(TAB, !on);
            } else {
                m.set_audible(on.then_some(TAB));
            }
            heard(&mut m, frames)
        };
        let out = tell(false, 48);
        assert!(out <= was + 1 && out > was / 2, "{at} {muted}: {out} {was}");
        let back = tell(true, 48);
        assert!(
            back <= was + 1 && back > was / 2,
            "{at} {muted}: {back} {was}"
        );
        assert!(tell(false, 4_800) <= was + 1);
    }
}

/// SPEC-11.3.6 (review 0193:B): what is left of one tab and the next tab
/// are held to the client's loudness together, and not after that.
#[test]
fn spec_11_3_6_two_tabs_are_held_together_only_while_both_are_heard() {
    let mut m = mixer();
    for tab in [TAB, 9] {
        let bytes: Vec<u8> = [32_000i16; 2_400]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        assert!(m.add(tab, 1, 48_000, &bytes));
    }
    assert!(m.play(TAB, 1, 1_000, 0, 1_000));
    take(&mut m, 480);
    m.set_audible(Some(9));
    assert!(m.play(9, 1, 1_000, 1_000, 1_000));
    let [l, r] = take(&mut m, 48);
    assert!(l[0] > 16_000 && l.iter().all(|s| (8_000..=16_384).contains(s)));
    assert!(r[0] < 9_000, "both sides alike: {}", r[0]);
    take(&mut m, 480_000);
    assert!(m.play(9, 1, 1_000, 1_000, 1_000));
    assert_eq!(take(&mut m, 1)[0], [16_000]);
    // A tab turned down goes out as loud as it was, in mono too.
    let mut m = mixer();
    m.choose_listening(Some(Listening::Mono));
    m.set_volume(TAB, 10);
    add(&mut m, 1, 48_000, &[32_000; 2_400]);
    assert!(m.play(TAB, 1, 1_000, 0, 1_000));
    let was = take(&mut m, 480)[0][479];
    m.set_audible(None);
    let [l, r] = take(&mut m, 48);
    assert!((was - l[0]).abs() <= 1 && l == r, "{was} {} {}", l[0], r[0]);
}

/// SPEC-11.3.6 (review 0193:C): the same bits in however small pieces,
/// with sounds that end, are dropped, and tabs that change.
#[test]
fn spec_11_3_6_the_loudest_are_the_same_in_small_pieces() {
    let taken = |piece: usize| {
        let mut m = with_music();
        // Loud only until just before a look begins.
        let mut pcm = vec![0i16; 520];
        pcm[..230].fill(32_000);
        pcm[230..].fill(9_000);
        add(&mut m, 5, 48_000, &pcm);
        let mut out = Vec::new();
        let mut go = |m: &mut Mixer, frames: usize| {
            (0..frames / piece).for_each(|_| out.extend(both(m, piece)));
        };
        assert!(m.play(TAB, 5, 1_000, 1_000, 1_000));
        go(&mut m, 480);
        (0..6).for_each(|_| assert!(m.play(TAB, 2, 1_000, 1_000, 1_000)));
        go(&mut m, 120);
        m.drop_sound(TAB, 2);
        go(&mut m, 2_400);
        m.set_audible(Some(9));
        go(&mut m, 120);
        m.set_audible(Some(TAB));
        assert!(m.play(TAB, 1, 1_000, 1_000, 1_000));
        go(&mut m, 2_400);
        out
    };
    let whole = taken(120);
    assert!(whole == taken(8) && whole == taken(1));
}

/// SPEC-11.3.6 (review 0193:D): plays that are cut off were in the sum
/// too, and a deep tone a little over is not bent.
#[test]
fn spec_11_3_6_what_is_cut_off_was_loud_and_deep_tones_stay_whole() {
    let mut m = with_music();
    (0..6).for_each(|_| assert!(m.play(TAB, 2, 1_000, 1_000, 1_000)));
    take(&mut m, 200);
    m.drop_sound(TAB, 2);
    let heard: Vec<f64> = (0..20).map(|_| music(&mut m)).collect();
    assert!(heard[2..].iter().all(|db| *db > -3.0), "{heard:.1?}");

    let mut m = mixer();
    add(&mut m, 1, 48_000, &wave(96_000, 1_200.0, 32_767.0));
    (0..2).for_each(|_| assert!(m.play(TAB, 1, 530, 530, 1_000)));
    take(&mut m, 24_000);
    let out = both(&mut m, 48_000);
    let of = |hz| crate::tests::part(&out, hz);
    let bent = of(120.0) / of(40.0);
    assert!(bent < 0.007, "{bent}");
}
