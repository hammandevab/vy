//! What a window holds its meshes to cost between frames (`counted.rs`)
//! against what they do (SPEC-9.3.3): a layer that grows past the budget is
//! cut, in the same frame when it grows at once, and within 64 when it does
//! so little by little.

use vy_dl::{Mesh, Op, Scene};

use crate::counted::Counted;
use crate::rough_tests::{cache, list, Dice, SIZES};
use crate::scene3d::{charge, layer, Charge};
use crate::stage::{look, mesh, models, stage, IDENTITY};
use crate::{ImageCache, Model};

const SIZE: (u32, u32, f32) = (32, 32, 1.0);

/// `n` triangles `size` across, in turn at each of `spots`.
fn strewn(n: usize, size: f32, spots: &[[f32; 3]]) -> Model {
    let mut positions = Vec::new();
    for k in 0..n {
        let at = spots[k % spots.len()];
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.0, 0.5)] {
            positions.push([at[0] + x * size, at[1] + y * size, at[2] + 1e-4 * k as f32]);
        }
    }
    let n = positions.len();
    Model {
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0; 2]; n],
        colors: vec![[200; 3]; n],
        indices: (0..n as u16).collect(),
        len: 8 + 38 * n as u64,
        skin: None,
        positions,
    }
}

/// Model 1 is a heap of a thousand triangles that covers much of the window
/// from near by, and model 2 is dust on every side of the eye: it may cost
/// much and costs little. Model 3 is as many triangles as are never asked
/// about by parts, half of them in such a heap and the others on every side of
/// the eye: it may cost as much whichever way the eye looks, and a little to
/// the side.
fn heap_and_dust() -> (ImageCache, Vec<Mesh>) {
    let spots = [[0.0, 0.0, -9.0], [0.0, 0.0, 9.0], [9.0, 0.0, 0.0]];
    let heap = [0.0, 0.0, 3.0];
    let [up, down] = [[0.0, 9.0, 0.0], [0.0, -9.0, 0.0]];
    let [right, left] = [[9.0, 0.0, 0.0], [-9.0, 0.0, 0.0]];
    let images = models(vec![
        strewn(1000, 1.0, &[heap]),
        strewn(200, 0.01, &spots),
        strewn(40, 1.0, &[heap, up, heap, down, heap, right, heap, left]),
    ]);
    let dust = |k: usize| Mesh {
        model: 2,
        ..moved([0.01 * k as f32, 0.0, 0.0])
    };
    (images, (0..150).map(dust).collect())
}

/// Fifty of model 3, `up` from where the eye sees their heaps.
fn heaps(up: f32) -> Vec<Mesh> {
    let heap = |k: usize| Mesh {
        model: 3,
        ..moved([0.001 * k as f32, up, 0.0])
    };
    (0..50).map(heap).collect()
}

/// The eye at `at`, turned `turn` radians from the way ahead to its right.
fn seen_from(at: [f32; 3], turn: f32) -> Scene {
    let (s, c) = turn.sin_cos();
    let rows = [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]];
    let mut view = IDENTITY;
    for (r, row) in rows.iter().enumerate() {
        view[4 * r..4 * r + 3].copy_from_slice(row);
        view[4 * r + 3] = -(0..3).map(|k| row[k] * at[k]).sum::<f32>();
    }
    Scene { view, ..stage() }
}

/// What the reference charges, and what a window does that has `counted`.
fn both(
    counted: &mut Counted,
    images: &ImageCache,
    (scene, meshes): (Scene, &[Mesh]),
    budget: u64,
) -> (Charge, Charge) {
    let mut ops = vec![Op::Scene(scene)];
    ops.extend(meshes.iter().map(|m| Op::Mesh(*m)));
    ops.push(Op::Look(look()));
    let lay = layer(&ops, images).unwrap();
    let (w, h, scale) = SIZE;
    let of = (1, &images.models);
    let held = counted.charge(&lay, of, SIZE, (budget, 0)).0;
    (charge(&lay, w, h, scale, budget), held)
}

fn moved(by: [f32; 3]) -> Mesh {
    let mut matrix = IDENTITY;
    for (k, v) in by.into_iter().enumerate() {
        matrix[4 * k + 3] = v;
    }
    Mesh { matrix, ..mesh() }
}

/// What it costs, by the reference.
fn cost(images: &ImageCache, seen: (Scene, &[Mesh])) -> u64 {
    both(&mut Counted::default(), images, seen, u64::MAX)
        .0
        .units
}

/// SPEC-9.3.3: an eye that jumps, by a turn or by a move, has all it sees
/// counted in the same frame, which is cut as the reference cuts it.
#[test]
fn spec_9_3_3_a_jump_is_counted_in_its_own_frame() {
    let (images, _) = heap_and_dust();
    let to = seen_from([0.0; 3], 0.0);
    let heap = vec![mesh()];
    for (from, meshes) in [
        // Turned to it, or moved to where it is ahead from above it.
        (seen_from([0.0; 3], 0.7), heap),
        (seen_from([0.0; 3], 0.7), heaps(0.0)),
        (seen_from([0.0, 2.2, 0.0], 0.0), heaps(0.0)),
    ] {
        let budget = (cost(&images, (from, &meshes)) + cost(&images, (to, &meshes))) / 2;
        let mut counted = Counted::default();
        for _ in 0..3 {
            let (exact, held) = both(&mut counted, &images, (from, &meshes), budget);
            assert_eq!((exact.cut, held.cut), (None, None));
        }
        let (exact, held) = both(&mut counted, &images, (to, &meshes), budget);
        assert!(exact.cut.is_some(), "{exact:?}");
        assert_eq!(held, exact);
    }
}

/// SPEC-9.3.3: what was not there, or has moved, costs the most it can or is
/// counted in the same frame, however much was held to fit in the one before.
#[test]
fn spec_9_3_3_what_is_new_is_never_held_to_cost_less() {
    let (images, dust) = heap_and_dust();
    let eye = seen_from([0.0; 3], 0.0);
    let with = |more: &[Mesh]| [&dust[..], more].concat();
    let away = moved([0.0, 0.0, 30.0]);
    for (before, after) in [
        // One that moves to before the eye, and one that comes there.
        (with(&[away]), with(&[mesh()])),
        (with(&[away]), with(&[away, mesh()])),
        // And some that may cost as much where they were.
        (heaps(2.2), heaps(1.0)),
    ] {
        let budget = (cost(&images, (eye, &before)) + cost(&images, (eye, &after))) / 2;
        let mut counted = Counted::default();
        for _ in 0..3 {
            let (exact, held) = both(&mut counted, &images, (eye, &before), budget);
            assert_eq!((exact.cut, held.cut), (None, None));
        }
        let (exact, held) = both(&mut counted, &images, (eye, &after), budget);
        assert!(exact.cut.is_some());
        assert_eq!(held, exact);
    }
    // And lists of all kinds, each with nothing from the one before it: what
    // does not fit is cut where the reference cuts it, and never said to fit.
    let mut dice = Dice(0xC0_0417);
    let (mut fits, mut not) = (0, 0);
    for _ in 0..40 {
        let images = cache(&mut dice);
        let (w, h, scale) = SIZES[dice.below(3)];
        let mut counted = Counted::default();
        for _ in 0..8 {
            let ops = list(&mut dice, w as f32 / scale, h as f32 / scale);
            let lay = layer(&ops, &images).unwrap();
            let all = charge(&lay, w, h, scale, u64::MAX).units;
            let budget = all * (80 + dice.below(60) as u64) / 100;
            let exact = charge(&lay, w, h, scale, budget);
            let of = (1, &images.models);
            let held = counted.charge(&lay, of, (w, h, scale), (budget, 0)).0;
            assert_eq!((held.meshes, held.cut), (exact.meshes, exact.cut));
            if exact.cut.is_none() {
                assert!(held.units >= exact.units && held.units <= budget);
                fits += 1;
            } else {
                not += 1;
            }
        }
    }
    assert!(fits > 50 && not > 50, "{fits} fit, {not} do not");
}

/// SPEC-9.3.3: what grows a little in each frame, as when one turns slowly
/// towards it or walks up to it, is found out within 64 frames, and cut from
/// then on as the reference cuts it; and nothing is cut before the reference
/// does.
#[test]
fn spec_9_3_3_what_grows_slowly_is_found_out_within_64_frames() {
    let (images, mut meshes) = heap_and_dust();
    meshes.push(mesh());
    let turns = |k: usize| seen_from([0.0; 3], 0.8 - 0.002 * k as f32);
    let walks = |k: usize| seen_from([0.0, 0.0, 0.005 * k as f32 - 2.0], 0.0);
    for way in [&turns as &dyn Fn(usize) -> Scene, &walks] {
        let [from, to] = [0, 400].map(|k| cost(&images, (way(k), &meshes)));
        for share in 1..6 {
            let budget = from + (to - from) * share / 6;
            let mut counted = Counted::default();
            let mut over = None;
            for k in 0..400 {
                let (exact, held) = both(&mut counted, &images, (way(k), &meshes), budget);
                if exact.cut.is_none() {
                    assert_eq!(held.cut, None, "frame {k}");
                    continue;
                }
                let first = *over.get_or_insert(k);
                if held.cut.is_some() {
                    assert_eq!(held, exact, "frame {k}");
                    println!("over at {first}, found out at {k}");
                    break;
                }
                assert!(k < first + 64, "frame {k}, over since {first}");
            }
            assert!(over.is_some());
        }
    }
}
