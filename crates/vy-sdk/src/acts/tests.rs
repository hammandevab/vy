//! Acts done with keys, the mouse and a gamepad.

use super::*;
use crate::event::Pad;
use crate::Modifiers;

const HEW: usize = 4;
const GUARD: usize = 5;
const LEAP: usize = 6;
static LIST: [Act; 7] = [
    Act::key("ahead", key::W).or(key::UP),
    Act::key("left", key::A).or(key::LEFT),
    Act::key("back", key::S).or(key::DOWN),
    Act::key("right", key::D).or(key::RIGHT),
    Act::mouse("hew", button::PRIMARY).pad(pad::WEST),
    Act::mouse("guard", button::SECONDARY).pad(trigger::LEFT),
    Act::key("leap", key::SPACE).pad(pad::SOUTH),
];
const NONE: Modifiers = Modifiers(0);

fn acts() -> Acts<7> {
    Acts::new(&LIST)
}

fn down(a: &mut Acts<7>, code: i32) -> bool {
    a.event(&Event::KeyDown {
        code,
        modifiers: NONE,
        repeat: false,
    })
}

fn up(a: &mut Acts<7>, code: i32) {
    a.event(&Event::KeyUp {
        code,
        modifiers: NONE,
    });
}

fn mouse(a: &mut Acts<7>, button: i32, down: bool) {
    let (x, y, modifiers) = (1.0, 2.0, NONE);
    let event = if down {
        Event::PointerDown {
            x,
            y,
            button,
            modifiers,
        }
    } else {
        Event::PointerUp {
            x,
            y,
            button,
            modifiers,
        }
    };
    a.event(&event);
}

fn delta(a: &mut Acts<7>, dx: f32, buttons: i32) {
    a.event(&Event::PointerDelta {
        dx,
        dy: 0.0,
        buttons,
        modifiers: NONE,
    });
}

fn pads(a: &mut Acts<7>, buttons: i32, left: (f32, f32), triggers: (f32, f32)) {
    a.event(&Event::Pad(Pad {
        buttons,
        left,
        triggers,
        ..Pad::default()
    }));
}

#[test]
fn an_act_is_done_with_whatever_there_is() {
    let mut a = acts();
    assert!(down(&mut a, key::SPACE) && a.holds(LEAP));
    a.event(&Event::KeyDown {
        code: key::SPACE,
        modifiers: NONE,
        repeat: true,
    });
    assert!(a.takes(LEAP) && !a.takes(LEAP), "once for each press");
    up(&mut a, key::SPACE);
    assert!(!a.holds(LEAP) && a.let_go(LEAP) && !a.let_go(LEAP));
    pads(&mut a, pad::SOUTH, (0.0, 0.0), (0.0, 0.9));
    assert!(a.takes(LEAP) && !a.holds(GUARD));
    pads(&mut a, 0, (0.0, 0.0), (0.8, 0.0));
    assert!(a.takes(GUARD) && a.holds(GUARD) && !a.holds(LEAP));
    // A key that is nobody's is left to the page.
    assert!(!down(&mut a, key::ESCAPE));
}

#[test]
fn one_goes_with_keys_or_a_stick_and_never_faster_than_one() {
    let ways = [0, 1, 2, 3];
    let mut a = acts();
    down(&mut a, key::W);
    assert_eq!(a.way(ways), [0.0, 1.0]);
    down(&mut a, key::RIGHT);
    let [x, y] = a.way(ways);
    assert!((x - y).abs() < 1.0e-6 && (x * x + y * y - 1.0).abs() < 1.0e-5);
    down(&mut a, key::S);
    assert_eq!(a.way(ways), [1.0, 0.0]);
    let mut a = acts();
    // Up on a stick is less than 0, and ahead.
    pads(&mut a, 0, (0.25, -0.5), (0.0, 0.0));
    assert_eq!(a.way(ways), [0.25, 0.5]);
    delta(&mut a, 100.0, 0);
    let [x, y] = a.looks(0.1);
    assert!((x - 0.24).abs() < 1.0e-5 && y == 0.0 && a.looks(0.1) == [0.0; 2]);
}

/// The right button is held as the left is pressed and let go: a browser
/// tells of the second only by what is held.
#[test]
fn two_buttons_are_two_however_they_are_told_of() {
    let mut a = acts();
    mouse(&mut a, button::SECONDARY, true);
    delta(&mut a, 1.0, button::mask(2) | button::mask(1));
    assert!(a.holds(GUARD) && a.holds(HEW) && a.takes(HEW));
    delta(&mut a, 1.0, button::mask(2));
    assert!(a.holds(GUARD) && !a.holds(HEW) && a.let_go(HEW));
    // Told of both ways it is one press.
    mouse(&mut a, button::PRIMARY, true);
    delta(&mut a, 1.0, button::mask(2) | button::mask(1));
    assert!(a.takes(HEW) && !a.takes(HEW));
    // Let go outside the window: the next that is told says so.
    delta(&mut a, 1.0, 0);
    assert!(!a.holds(GUARD) && !a.holds(HEW));
}

#[test]
fn what_is_held_since_before_a_menu_strikes_no_one_after_it() {
    let mut a = acts();
    down(&mut a, key::W);
    mouse(&mut a, button::PRIMARY, true);
    a.rests();
    assert!(!a.takes(HEW) && !a.holds(HEW) && a.way([0, 1, 2, 3]) == [0.0; 2]);
    delta(&mut a, 3.0, button::mask(1));
    assert!(!a.holds(HEW) && !a.takes(HEW), "it was down already");
    mouse(&mut a, button::PRIMARY, false);
    assert!(!a.let_go(HEW), "nor is it let go of");
    mouse(&mut a, button::PRIMARY, true);
    assert!(a.takes(HEW) && a.holds(HEW));
    // The other key of the same act counts at once.
    down(&mut a, key::UP);
    assert_eq!(a.way([0, 1, 2, 3]), [0.0, 1.0]);
    // Hidden, nothing is down.
    a.event(&Event::Visibility { visible: false });
    assert!(!a.holds(HEW) && a.down == Down::default());
}

#[test]
fn the_screen_says_what_was_used_last() {
    let mut a = acts();
    let said = |a: &Acts<7>, k: usize| a.sign(k).unwrap().name(&Words::SWEDISH);
    assert_eq!(
        (said(&a, 0), said(&a, LEAP)),
        ("W".into(), "Mellanslag".into())
    );
    assert_eq!(said(&a, HEW), "vänster musknapp");
    pads(&mut a, 0, (0.0, 0.1), (0.0, 0.0));
    assert!(!a.by_pad(), "one that lies on the table");
    pads(&mut a, pad::SOUTH, (0.0, 0.0), (0.0, 0.0));
    assert_eq!((said(&a, LEAP), said(&a, GUARD)), ("A".into(), "LT".into()));
    assert_eq!(said(&a, 0), "W", "it has no button there");
    down(&mut a, key::W);
    assert_eq!(said(&a, LEAP), "Mellanslag");
    let name = |s: Sign| s.name(&Words::ENGLISH);
    let one = Sign::Key(key::ONE);
    let zero = Sign::Key(key::ONE + 9);
    assert_eq!(
        (name(one), name(zero), name(Sign::Key(0x3A))),
        ("1".into(), "0".into(), "F1".into())
    );
}

#[test]
fn a_player_may_change_them_and_nothing_is_left_without() {
    let mut a = acts();
    assert_eq!(a.sets(LEAP, Sign::Key(key::E)), None);
    assert!(!down(&mut a, key::SPACE));
    down(&mut a, key::E);
    assert!(a.takes(LEAP));
    // W is taken: who goes ahead gets E instead.
    assert_eq!(a.sets(LEAP, Sign::Key(key::W)), Some(0));
    assert_eq!(
        (a.bind(LEAP).keys[0], a.bind(0).keys),
        (key::W, [key::E, key::UP])
    );
    assert_eq!(a.sets(HEW, Sign::Pad(pad::SOUTH)), Some(LEAP));
    assert_eq!(a.bind(LEAP).pad, pad::WEST);
    // Kept and taken up again, by a page with another list too.
    let kept = a.kept();
    let bytes = crate::wire::Wire::to_bytes(&kept);
    let kept: Vec<Kept> = crate::wire::Wire::from_bytes(&bytes).unwrap();
    let mut b = acts();
    b.takes_up(&kept);
    assert_eq!(b.binds, a.binds);
    static OTHER: [Act; 1] = [Act::key("fly", key::W)];
    let mut c = Acts::new(&OTHER);
    c.takes_up(&kept);
    assert_eq!(c.bind(0).keys, [key::W, 0]);
    a.resets();
    assert!(a.kept().is_empty());
}
