//! The desk against the mock: what it writes in the list.

use crate::error::VyError;
use crate::mock;
use crate::snd;
use crate::sound::*;
use crate::ResourceId;
use alloc::vec;
use alloc::vec::Vec;
use vy_abi::scene;

/// A QOA file's form and nothing in it.
fn file(samples: u32, channels: u8, rate: u32) -> Vec<u8> {
    let mut f = b"qoaf".to_vec();
    f.extend(samples.to_be_bytes());
    let mut left = samples;
    while left > 0 {
        let here = left.min(scene::QOA_FRAME);
        let bytes = scene::qoa_frame_bytes(here, channels);
        let at = f.len();
        f.push(channels);
        f.extend(&rate.to_be_bytes()[1..]);
        f.extend((here as u16).to_be_bytes());
        f.extend((bytes as u16).to_be_bytes());
        f.resize(at + bytes, 0);
        left -= here;
    }
    f
}

/// The mock with a file 1 of one channel, half a second, and files 2 and
/// 3 of two, eight seconds.
fn clips() -> [Clip; 3] {
    mock::reset();
    mock::with(|h| {
        h.files.insert(1, file(24_000, 1, 48_000));
        h.files.insert(2, file(384_000, 2, 48_000));
        h.files.insert(3, file(384_000, 2, 48_000));
    });
    [1, 2, 3].map(|k| Clip::open(ResourceId(k)).unwrap())
}

fn last() -> (scene::Head, Vec<scene::Voice>) {
    mock::with(|h| {
        let list = h.sound_lists.last().expect("a list");
        let list = scene::Scene::read(list).expect("a list that is one");
        (list.head(), list.voices().collect())
    })
}

/// A frame at `ms` with what `f` does in it, and its voices.
fn frame(desk: &mut Desk, ms: i64, f: impl FnOnce(&mut Desk)) -> Vec<scene::Voice> {
    mock::with(|h| h.lists_in_frame = 0);
    desk.frame(ms);
    f(desk);
    desk.send().unwrap();
    last().1
}

/// SPEC-M.2.2: a clip knows how long its file is, and what is no such
/// file is none.
#[test]
fn spec_m_2_2_a_clip_is_opened() {
    let [step, tune, _] = clips();
    assert_eq!(
        (step.samples, step.rate, step.ms()),
        (24_000, 48_000, 500.0)
    );
    assert_eq!((tune.samples, tune.rate), (384_000, 48_000));
    mock::with(|h| h.files.insert(4, vec![1, 2, 3]));
    assert_eq!(Clip::open(ResourceId(4)), Err(VyError::Arg));
    assert_eq!(Clip::open(ResourceId(9)), Err(VyError::Resource));
    snd::drop_sound(step.id).unwrap();
    assert_eq!(snd::drop_sound(step.id), Err(VyError::Arg));
}

/// SPEC-M.3.2: whatever a page says of a voice, the desk writes a list
/// the client takes.
#[test]
fn spec_m_3_2_the_desk_writes_lists_that_are_taken() {
    let [step, tune, _] = clips();
    let mut desk = Desk::new();
    desk.echo = Echo {
        decay_ms: 99_999.0,
        damp: -3.0,
    };
    let voices = frame(&mut desk, 0, |d| {
        d.shot(
            Voice::new(step)
                .at([3.0, 0.0, 4.0])
                .reach(0.0, 0.0)
                .strength(7.0)
                .pitch(99.0)
                .muffle(-1.0)
                .echo(f32::NAN),
        );
        d.shot(Voice::new(tune).pan(-9.0).looped());
        d.hold(5, Voice::new(step).around(100, 24_000).priority(9));
        d.hold(5, Voice::new(step).around(200, 24_000).priority(8));
    });
    assert_eq!(voices.len(), 3);
    assert_eq!((voices[0].loop_from, voices[0].priority), (200, 8));
    let (shot, tune) = (voices[1], voices[2]);
    assert!(shot.placed && shot.near < shot.far);
    assert_eq!(
        (shot.strength, shot.pitch, shot.muffle, shot.echo),
        (1_000, 4_000, 0, 0)
    );
    assert_eq!((tune.place[0], tune.loop_to), (-1.0, 384_000));
    assert_eq!((last().0.decay, last().0.damp), (10_000, 0));

    // More than a list holds: the least important are left out.
    let voices = frame(&mut desk, 16, |d| {
        for k in 0..400 {
            d.shot(Voice::new(step).priority((k % 200) as u8));
        }
        d.hold(1, Voice::new(step).priority(255));
    });
    assert_eq!(voices.len(), 256);
    assert!(voices.iter().any(|v| v.priority == 255));
    assert!(voices.iter().all(|v| v.priority >= 72));
}

/// SPEC-M.3.3: a shot has a key of its own and stays until it is over;
/// what a frame holds is there while it is held.
#[test]
fn spec_m_3_3_shots_end_and_what_is_held_stays() {
    let [step, _, _] = clips();
    let mut desk = Desk::new();
    let mut shot = None;
    let first = frame(&mut desk, 0, |d| {
        shot = Some(d.shot(Voice::new(step)));
        d.shot(Voice::new(step).pitch(2.0));
        d.hold(7, Voice::new(step).looped());
    });
    let shot = shot.unwrap();
    assert_eq!(first.len(), 3);
    let held = first[0].key;
    let on = frame(&mut desk, 300, |d| {
        d.hold(7, Voice::new(step).looped());
        *d.voice(shot).unwrap() = Voice::new(step).at([1.0, 0.0, 0.0]);
    });
    assert_eq!(
        on.iter().map(|v| v.key).collect::<Vec<_>>(),
        [held, first[1].key, first[2].key]
    );
    assert!(on[1].placed);
    assert!(desk.moving());
    // The one at twice the pitch is over first; the hold is let go.
    let on = frame(&mut desk, 500, |_| {});
    assert_eq!(on.iter().map(|v| v.key).collect::<Vec<_>>(), [first[1].key]);
    frame(&mut desk, 710, |_| {});
    assert!(last().1.is_empty() && !desk.moving());
    assert!(desk.voice(shot).is_none());
    let looped = desk.shot(Voice::new(step).looped());
    assert_eq!(frame(&mut desk, 99_999, |_| {}).len(), 1);
    assert!(!desk.moving(), "what goes round needs no frames");
    desk.stop(looped);
    assert!(frame(&mut desk, 100_000, |_| {}).is_empty());
}

/// SPEC-F.2.5, SPEC-M.3.2: before the first press nothing is heard, the
/// shots are dropped, and the music begins when a list is taken.
#[test]
fn spec_m_3_2_before_a_press_nothing_begins() {
    let [step, tune, _] = clips();
    mock::with(|h| h.play_refusal = vy_abi::err::E_GESTURE);
    let mut desk = Desk::new();
    desk.frame(0);
    desk.shot(Voice::new(step));
    desk.music.play(Tune::new(vec![tune], 120.0, 4));
    assert_eq!(desk.send(), Err(VyError::Gesture));
    mock::with(|h| h.play_refusal = 0);
    // A moment later, while the shot would still go on.
    assert_eq!(frame(&mut desk, 100, |_| {}).len(), 1);
    desk.music.play(Tune::new(vec![tune], 120.0, 4));
    let voices = frame(&mut desk, 60_000, |_| {});
    assert_eq!(voices.len(), 1);
    // Half a second later the next bar is the second one's end: the two
    // seconds of four beats, not a place counted from the minute before.
    let voices = frame(&mut desk, 60_500, |d| {
        d.music.next(Tune::new(vec![tune], 120.0, 4));
    });
    assert_eq!(voices.len(), 1, "asked for after the frame's own step");
    let voices = frame(&mut desk, 60_516, |_| {});
    assert_eq!((voices[0].until, voices[1].at), (96_000, 96_000));
}

/// Speech makes the music step back, and it comes again after.
#[test]
fn a_bus_ducks_another() {
    let [step, tune, _] = clips();
    let (speech, music) = (Bus(1), Bus(2));
    let mut desk = Desk::new();
    desk.duck(speech, music, 0.4);
    desk.set_bus(music, 0.5);
    desk.music.bus = music;
    desk.music.play(Tune::new(vec![tune], 100.0, 4));
    let mut strengths = Vec::new();
    for ms in (0..1_400).step_by(20) {
        let voices = frame(&mut desk, ms, |d| {
            if ms == 200 {
                d.shot(Voice::new(step).bus(speech));
            }
        });
        strengths.push(voices[0].strength);
    }
    assert_eq!(strengths[..11], [500; 11]);
    let least = strengths.iter().position(|s| *s == 200).unwrap();
    assert!(
        (13..=16).contains(&least),
        "within a tenth of a second: {least}"
    );
    // Half a second of speech from 200 ms, and 400 ms back.
    assert_eq!(strengths[35], 200);
    assert!(strengths[37] > 200 && strengths[50] < 500 && strengths[58] == 500);
    assert!(!desk.moving());
}

/// SPEC-M.3.4, SPEC-M.3.5: a tune begins where the one before it comes to
/// its next bar, also where that is the end of its loop, and leaves the
/// list when it has.
#[test]
fn spec_m_3_5_music_changes_on_the_bar() {
    let [_, one, two] = clips();
    let calm = || Tune::new(vec![one, two], 120.0, 4);
    let wild = || Tune::new(vec![two], 90.0, 4);
    // Asked for at `ask` ms: the bar it begins at, of 96 000 samples.
    for (ask, at, ends) in [
        (300, 96_000, false),
        (1_990, 192_000, false),
        (7_000, 384_000, true),
        (9_000, 96_000, false),
    ] {
        let mut desk = Desk::new();
        desk.music.play(calm());
        let before = frame(&mut desk, 0, |_| {});
        assert_eq!(before.len(), 2);
        assert!(before.iter().all(|v| v.loop_to == 384_000 && v.until == 0));
        frame(&mut desk, ask - 16, |d| d.music.next(wild()));
        assert!(desk.moving());
        let voices = frame(&mut desk, ask, |_| {});
        assert_eq!(voices.len(), 3, "{ask}");
        for v in &voices[..2] {
            assert_eq!((v.until, v.loop_to == 0), (at, ends), "{ask}");
        }
        assert_eq!((voices[2].after, voices[2].at), (before[0].key, at));
        assert_eq!(voices[2].loop_to, 384_000);
        if ask == 300 {
            // Around the bar both are there: the two clocks differ some.
            for ms in [1_950, 2_100] {
                assert_eq!(frame(&mut desk, ms, |_| {}).len(), 3);
            }
        }
        // Past the bar and a little more, the old one is gone, and the
        // new one is the same voice.
        let voices = frame(&mut desk, ask + 2_600, |_| {});
        assert_eq!(voices.len(), 1);
        assert!(!desk.moving());
        // The next change counts from where the new one began: bars of
        // 128 000 samples.
        frame(&mut desk, ask + 2_616, |d| d.music.next(calm()));
        let voices = frame(&mut desk, ask + 2_632, |_| {});
        assert_eq!((voices[0].until, voices.len()), (128_000, 3));
    }
}

/// The layers of a tune are as strong as the page says, over the time it
/// says, and stopped music is gone.
#[test]
fn layers_fade() {
    let [_, one, two] = clips();
    let mut desk = Desk::new();
    desk.music.layer(1, 0.0, 0.0);
    desk.music.play(Tune::new(vec![one, two], 120.0, 4));
    assert_eq!(frame(&mut desk, 0, |_| {})[1].strength, 0);
    desk.music.layer(1, 1.0, 1_000.0);
    let half = frame(&mut desk, 500, |_| {});
    assert_eq!((half[0].strength, half[1].strength), (1_000, 500));
    assert_eq!(frame(&mut desk, 2_000, |_| {})[1].strength, 1_000);
    assert!(!desk.moving() && desk.music.playing());
    desk.music.stop();
    assert!(frame(&mut desk, 2_016, |_| {}).is_empty());
}

/// What is in the way, and how a room echoes, in a world of one wall and
/// one of a box.
#[test]
fn walls_and_rooms_are_felt() {
    let ear = [0.0, 1.7, 0.0];
    let mut rays = 0;
    // A wall at z = 2, wide or as wide as a post.
    let mut wall = |half: f32| {
        behind(
            |a, b| {
                rays += 1;
                let t = (2.0 - a[2]) / (b[2] - a[2]);
                let x = a[0] + (b[0] - a[0]) * t;
                if (0.0..1.0).contains(&t) && x.abs() < half {
                    t
                } else {
                    1.0
                }
            },
            ear,
            [0.0, 1.7, 5.0],
            1.0,
        )
    };
    assert_eq!(wall(0.0), 0.0);
    let post = wall(0.2);
    assert!((post - 0.7).abs() < 1e-3, "{post}");
    assert_eq!(wall(50.0), 1.0);
    assert_eq!(rays, 1 + 5 + 5);

    let felt = |half: f32| {
        let mut room = Room::default();
        for _ in 0..8 {
            // The way out of a box `half` to each side.
            room.feel(
                |a, b| {
                    (0..3).fold(1.0f32, |t, k| {
                        let d = b[k] - a[k];
                        if d == 0.0 {
                            return t;
                        }
                        t.min((half * d.signum() - a[k]) / d)
                    })
                },
                [0.0; 3],
                2,
            );
        }
        (room.echo().decay_ms, room.amount())
    };
    let (closet, hall, open) = (felt(1.0), felt(12.0), felt(100.0));
    assert!((150.0..500.0).contains(&closet.0), "{closet:?}");
    assert!((1_500.0..5_000.0).contains(&hall.0), "{hall:?}");
    assert!(closet.1 > hall.1 && hall.1 > 0.1);
    assert_eq!(open, (0.0, 0.0));
}

/// Towards is higher and away lower, by as much as sound is fast.
#[test]
fn doppler_is_as_it_is() {
    let l = Listener::default();
    let still = [0.0; 3];
    let of = |v: f32| doppler(&l, still, [0.0, 0.0, 10.0], [0.0, 0.0, v]);
    assert!((of(-34.3) - 1.111).abs() < 1e-3);
    assert!((of(34.3) - 0.909).abs() < 1e-3);
    assert_eq!(of(0.0), 1.0);
    let mine = doppler(&l, [0.0, 0.0, 34.3], [0.0, 0.0, 10.0], still);
    assert!((mine - 1.1).abs() < 1e-3);
    assert_eq!(doppler(&l, still, still, [300.0; 3]), 1.0);
}

/// A sound the page could not have is silent, alone and as a layer, and
/// the rest is as it was.
#[test]
fn a_sound_that_is_not_there_is_silent() {
    let [step, pad, _] = clips();
    let none = Clip::open(ResourceId(9)).unwrap_or_default();
    assert_eq!((none, none.ms()), (Clip::default(), 0.0));
    let mut desk = Desk::new();
    desk.music.play(Tune::new(vec![none, pad], 120.0, 4));
    let list = frame(&mut desk, 0, |d| {
        d.shot(Voice::new(none));
        d.hold(1, Voice::new(none).looped());
        d.hold(2, Voice::new(step));
    });
    let sounds: Vec<u32> = list.iter().map(|v| v.sound).collect();
    assert_eq!(sounds, [pad.id.0, step.id.0]);
    assert_eq!(list[0].loop_to, 384_000);
    desk.music.next(Tune::new(vec![none], 120.0, 4));
    assert_eq!(frame(&mut desk, 500, |_| ()).len(), 1);
}

/// SPEC-M.3.3: a shot there is no room for is over, and does not begin
/// again from its beginning; what goes round comes back.
#[test]
fn spec_m_3_3_a_shot_without_room_does_not_begin_again() {
    let [step, _, _] = clips();
    let mut desk = Desk::new();
    let first = frame(&mut desk, 0, |d| {
        d.shot(Voice::new(step).priority(1));
        d.shot(Voice::new(step).priority(1).looped());
    });
    assert_eq!(first.len(), 2);
    let crowd = |d: &mut Desk| {
        (0..260).for_each(|k| d.hold(k, Voice::new(step).looped()));
    };
    assert_eq!(frame(&mut desk, 100, crowd).len(), 256);
    let after = frame(&mut desk, 200, |_| {});
    assert_eq!(after, first[1..]);
}

/// SPEC-M.3.5: a tune that goes once ends, and the next begins at the
/// bar, at its end when that is first, or at once when it is over; and
/// the bars after are counted from there.
#[test]
fn spec_m_3_5_a_tune_that_goes_once_ends() {
    let [short, long, _] = clips();
    // Half a second of a bar of two seconds.
    let sting = || Tune::new(vec![short], 120.0, 4).once();
    let calm = || Tune::new(vec![long], 120.0, 4);
    let mut desk = Desk::new();
    desk.music.play(sting());
    assert_eq!(frame(&mut desk, 0, |_| {}).len(), 1);
    frame(&mut desk, 100, |d| d.music.next(calm()));
    let voices = frame(&mut desk, 116, |_| {});
    assert_eq!((voices[0].until, voices[1].at), (24_000, 24_000));
    // The next one began at 500 ms: its bars are at 2 500, 4 500 …
    frame(&mut desk, 3_000, |d| d.music.next(calm()));
    let voices = frame(&mut desk, 3_016, |_| {});
    assert_eq!(voices[0].until, 192_000);

    let mut desk = Desk::new();
    desk.music.play(sting());
    frame(&mut desk, 0, |_| {});
    assert!(desk.music.playing());
    assert!(frame(&mut desk, 800, |_| {}).is_empty() && !desk.music.playing());
    frame(&mut desk, 816, |d| d.music.next(calm()));
    let voices = frame(&mut desk, 832, |_| {});
    assert_eq!((voices.len(), voices[0].after), (1, 0));
}

/// A take that lies beyond the file, or is of nothing, does not make the
/// client refuse all that is heard.
#[test]
fn a_part_that_is_not_there_takes_nothing_with_it() {
    let [step, ..] = clips();
    let all = step.samples;
    for (from, samples) in [(0, 0), (all, 100), (30_000_000, 100), (u32::MAX, u32::MAX)] {
        for voice in [
            Voice::new(step).part(from, samples),
            Voice::new(step).looped().part(from, samples),
        ] {
            let mut desk = Desk::new();
            desk.frame(0);
            let v = frame(&mut desk, 16, |d| d.hold(1, voice));
            assert_eq!(v.len(), 1);
            assert!(
                v[0].until != 0 || v[0].loop_to != 0,
                "all of it: {:?}",
                v[0]
            );
            assert!(v[0].fits(all, 1), "{from} {samples}: {:?}", v[0]);
        }
    }
}

/// SPEC-M.3.3, SPEC-M.3.4: a take of a file with many is heard from its first
/// sample and never after its last.
#[test]
fn spec_m_3_4_a_part_is_heard_from_its_first_and_never_after_its_last() {
    let [step, tune, _] = clips();
    let mut desk = Desk::new();
    desk.frame(0);
    // The fade of 5 ms is over where the take begins.
    let v = frame(&mut desk, 16, |d| {
        d.shot(Voice::new(step).part(10_240, 4_800));
    });
    assert_eq!((v[0].from, v[0].until), (10_240 - 240, 15_040));
    // It is over after its own tenth of a second, not after the file's half.
    let v = frame(&mut desk, 16 + 100 + 199, |_| {});
    assert_eq!(v.len(), 1);
    assert!(frame(&mut desk, 16 + 100 + 201, |_| {}).is_empty());
    // At another pitch the fade is as long, and the take is not.
    for (pitch, before) in [(4.0, 960), (0.25, 60)] {
        let v = frame(&mut desk, 1_000, |d| {
            d.hold(1, Voice::new(step).pitch(pitch).part(10_240, 4_800));
        });
        assert_eq!((v[0].from, v[0].until), (10_240 - before, 15_040));
        assert_eq!(
            Voice::new(step).pitch(pitch).part(0, 4_800).ms(),
            100.0 / pitch
        );
    }
    // The first of the file has nothing before it, the last nothing after.
    let v = frame(&mut desk, 1_016, |d| {
        d.hold(1, Voice::new(step).part(100, 99_999));
    });
    assert_eq!((v[0].from, v[0].until), (0, 24_000));
    // Around and around it, whichever is said first.
    for voice in [
        Voice::new(tune).part(5_120, 48_000).looped(),
        Voice::new(tune).looped().part(5_120, 48_000),
    ] {
        let v = frame(&mut desk, 1_032, |d| d.hold(2, voice));
        assert_eq!((v[0].from, v[0].until), (4_880, 0));
        assert_eq!((v[0].loop_from, v[0].loop_to), (5_120, 53_120));
    }
}

/// The music is down as the first word comes, stays there between two
/// sentences and comes back slowly.
#[test]
fn the_music_does_not_pump_between_two_sentences() {
    let [word, tune, _] = clips();
    let (speech, music) = (Bus(1), Bus(2));
    let mut desk = Desk::new();
    desk.duck_over(speech, music, 0.4, DuckTimes::SPEECH);
    let mut at = 0;
    let mut run = |desk: &mut Desk, ms: i64, soon: bool| -> Vec<u16> {
        let until = at + ms;
        let mut all = Vec::new();
        while at < until {
            at += 20;
            let v = frame(desk, at, |d| {
                d.hold(1, Voice::new(tune).looped().bus(music));
                if soon {
                    d.soon(speech);
                }
            });
            all.extend(
                v.iter()
                    .filter(|v| v.sound == tune.id.0)
                    .map(|v| v.strength),
            );
        }
        all
    };
    let whole = scene::WHOLE;
    let low = (0.4 * f32::from(whole) + 0.5) as u16;
    assert_eq!(run(&mut desk, 40, false), [whole; 2]);
    // It is being unpacked.
    let down = run(&mut desk, 300, true);
    assert_eq!(down.last(), Some(&low), "{down:?}");
    for _ in 0..2 {
        desk.shot(Voice::new(word).bus(speech));
        // Half a second of speech, and as long a silence.
        assert!(run(&mut desk, 1_000, false).iter().all(|s| *s == low));
    }
    run(&mut desk, 600, false);
    let up = run(&mut desk, 1_800, false);
    assert!(up.is_sorted() && up.last() == Some(&whole), "{up:?}");
    assert!(up.windows(2).all(|w| w[1] - w[0] < whole / 60));
    // Said once and never again: it comes back by itself.
    run(&mut desk, 20, true);
    run(&mut desk, 3_000, false);
    assert_eq!(run(&mut desk, 20, false), [whole]);
}

/// From one tune to another in a time of its own, and to a third in the
/// middle of it.
#[test]
fn a_tune_fades_into_another() {
    let [_, one, two] = clips();
    let tune = |c: Clip| Tune::new(vec![c], 120.0, 4);
    let mut desk = Desk::new();
    let strong = |v: &[scene::Voice], c: Clip| {
        v.iter()
            .filter(|v| v.sound == c.id.0)
            .map(|v| f32::from(v.strength) / f32::from(scene::WHOLE))
            .collect::<Vec<f32>>()
    };
    let v = frame(&mut desk, 0, |d| d.music.fade_to(tune(one), 1_000.0));
    assert_eq!(strong(&v, one), [1.0], "with nothing before it is there");
    assert!(!desk.moving());
    let key = v[0].key;
    frame(&mut desk, 100, |d| d.music.fade_to(tune(two), 1_000.0));
    assert!(desk.moving());
    let v = frame(&mut desk, 600, |_| {});
    let (a, b) = (strong(&v, one)[0], strong(&v, two)[0]);
    assert!((a * a + b * b - 1.0).abs() < 0.01 && (a - b).abs() < 0.01);
    assert!(v.iter().any(|v| v.key == key && v.until == 0));
    // Back again: the first goes on out, and begins anew under another key.
    frame(&mut desk, 610, |d| d.music.fade_to(tune(one), 500.0));
    let v = frame(&mut desk, 800, |_| {});
    assert_eq!(strong(&v, one).len(), 2, "{v:?}");
    let v = frame(&mut desk, 1_200, |_| {});
    assert_eq!((strong(&v, one), v.len()), (vec![1.0], 1));
    assert!(v[0].key != key && !desk.moving());
    // And out.
    desk.music.fade_out(300.0);
    assert_eq!(frame(&mut desk, 1_350, |_| {}).len(), 1);
    assert!(frame(&mut desk, 1_520, |_| {}).is_empty() && !desk.music.playing());
}

/// Everything, and the echo's tail, is silent behind the gate.
#[test]
fn nothing_is_heard_when_the_gate_is_shut() {
    let [step, tune, _] = clips();
    let mut desk = Desk::new();
    desk.echo = Echo {
        decay_ms: 2_000.0,
        damp: 0.5,
    };
    desk.music.play(Tune::new(vec![tune], 120.0, 4));
    desk.gate = 0.0;
    let v = frame(&mut desk, 16, |d| d.hold(1, Voice::new(step)));
    assert!(v.len() == 2 && v.iter().all(|v| v.strength == 0));
    assert_eq!(last().0.decay, 0);
}
