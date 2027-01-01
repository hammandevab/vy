//! Granskning 0100 (Arena 24, grenen landminor): the page's side of the
//! mines, tried by someone who did not write it. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0100-landminor.md`; the others hold on it.

use crate::keys::{act, Keys, NONE};
use crate::shop::{self, GROUPS};
use alloc::vec::Vec;
use vy_sdk::mock;

/// Keys kept by Arena before the mines, 25 acts: the mine's act begins
/// with 8, as in a new game; and where the player had set 8 to something
/// else, that stays, and the mine has no key until the player gives it
/// one.
#[test]
fn review_0100_keys_kept_before_the_mines_take_8_only_where_it_is_free() {
    let kept = |set: &[[i32; 2]]| {
        let mut b = alloc::vec![1u8, set.len() as u8];
        for place in set {
            for code in place {
                b.extend_from_slice(&(*code as u16).to_le_bytes());
            }
        }
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.storage = true;
            h.state.insert(b"arena-keys".to_vec(), b.clone());
        });
        Keys::load()
    };
    let new = Keys::new().set;
    assert_eq!(new[act::MINE], [0x25, NONE], "8 in a new game");
    let k = kept(&new[..act::MINE]);
    assert_eq!(k.set[act::MINE], [0x25, NONE], "8 for the mine");
    assert_eq!(k.act_of(0x25), Some(act::MINE));
    let mut mine = new;
    mine[act::KNIFE] = [0x25, NONE];
    let k = kept(&mine[..act::MINE]);
    assert_eq!(k.act_of(0x25), Some(act::KNIFE), "the player's 8 stays");
    assert_eq!(k.set[act::MINE], [NONE, NONE], "and the mine has none");
    mock::reset();
    crate::skar_tests::hand_over();
}

/// Fynd 6. The shop has five rows a group since the mines: in a window
/// of 640 by 480, where the page shows the shop's picture (granskning
/// 0075), the panel is 64 pixels higher than the window, and the
/// grenades' last row, the mines, and the line that says how to buy are
/// under its edge. (With four rows it was 478 high, and fitted.) In the
/// other windows every row is in the window.
#[test]
fn review_0100_every_row_of_the_shop_is_in_the_window() {
    let mut out = Vec::new();
    for (w, h) in [
        (1280.0f32, 800.0f32),
        (1280.0, 720.0),
        (800.0, 600.0),
        (640.0, 480.0),
        (400.0, 600.0),
    ] {
        let l = shop::layout(w, h, |ph| crate::shop_top(h, ph));
        for (g, (_, wares)) in GROUPS.iter().enumerate() {
            for (k, ware) in wares.iter().enumerate() {
                let r = l.rows[g][k];
                if r.y < 0.0 || r.y + r.h > h {
                    out.push(alloc::format!(
                        "{w} x {h}: {} from {} to {}",
                        ware.name,
                        r.y,
                        r.y + r.h
                    ));
                }
            }
        }
        if l.panel.y + l.panel.h > h {
            out.push(alloc::format!(
                "{w} x {h}: the panel to {} (the help line at {})",
                l.panel.y + l.panel.h,
                l.help.y
            ));
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}
