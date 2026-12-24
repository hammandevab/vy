//! The gamepads of the machine, for the page that is shown (SPEC appendix
//! L.33, SPEC-11.3.14): which one the page is told of, from when, and its
//! state in the measure of a `PAD` event. A thread of its own looks at
//! them, and only while [`Pads::want`] has asked for it.
//!
//! Read through XInput on Windows and the joystick devices on Linux; on
//! other systems no gamepad is read, and no page is told of one.

#![deny(missing_docs)]

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use vy_abi::pad;

/// How many gamepads are looked at.
const SLOTS: usize = 4;

/// How often a gamepad that is there is read.
const EVERY: Duration = Duration::from_millis(4);

/// How often a place without one is looked in: on some systems that takes
/// long.
const LOOK: Duration = Duration::from_secs(1);

/// The part of a stick's way nearest the middle that counts as rest.
const REST: f32 = 0.15;

/// The part of a trigger's way that counts as let go.
const TRIGGER_REST: f32 = 0.05;

/// A gamepad's state as the four arguments of a `PAD`.
pub type State = [i32; 4];

/// Which gamepad the page is told of, and from when: the one whose button
/// was last pressed, from the first press after the page was given its
/// turn (SPEC-L.33.3).
#[derive(Default)]
struct Watch {
    /// The buttons down at the last look; `None` before the first, so
    /// that a button held since before is no press.
    held: [Option<i32>; SLOTS],
    who: Option<usize>,
}

impl Watch {
    /// What the gamepad in place `i` says now, `None` when there is none.
    /// Returns the page's new state, if this is the page's gamepad.
    fn feed(&mut self, i: usize, state: Option<State>) -> Option<State> {
        let Some(state) = state else {
            self.held[i] = None;
            if self.who == Some(i) {
                self.who = None;
                return Some([0; 4]);
            }
            return None;
        };
        let pressed = self.held[i].is_some_and(|held| state[0] & !held != 0);
        self.held[i] = Some(state[0]);
        if pressed {
            self.who = Some(i);
        }
        (self.who == Some(i)).then_some(state)
    }
}

/// How many steps a stick or a trigger has from rest to its end: enough for
/// any game, and too few to know one gamepad from another by what its own
/// parts give at their ends (granskning 0181).
const STEPS: f32 = 127.0;

/// A part of the way, −1 to 1, in those steps, as a `PAD` says it.
fn part(v: f32) -> i32 {
    ((v * STEPS).round() * pad::FULL as f32 / STEPS).round() as i32
}

/// A stick at `(x, y)`, −1 to 1 with y down, without the way nearest the
/// middle: that part is 0 and the rest goes from 0 to 1, in the stick's
/// own direction.
fn stick(x: f32, y: f32) -> i32 {
    let far = x.hypot(y);
    if far.is_nan() || far <= REST {
        return 0;
    }
    let to = ((far.min(1.0) - REST) / (1.0 - REST)) / far;
    pad::stick(part(x * to), part(y * to))
}

/// The triggers, 0 to 1 each.
fn triggers(left: f32, right: f32) -> i32 {
    let way = |v: f32| part(((v - TRIGGER_REST) / (1.0 - TRIGGER_REST)).clamp(0.0, 1.0));
    pad::triggers(way(left), way(right))
}

/// What was read since the window last took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Read {
    /// The turn it was read in.
    pub turn: u64,
    /// The newest state.
    pub state: State,
    /// The buttons that went down, also those let go of again since.
    pub pressed: i32,
}

/// What the page's turn is and what was read in it, between the window and
/// the thread.
#[derive(Default)]
struct Slip {
    /// The turn that wants a gamepad; `None` while no page does.
    want: Option<u64>,
    /// What was read and not yet taken.
    new: Option<Read>,
    closed: bool,
}

#[derive(Default)]
struct Shared {
    slip: Mutex<Slip>,
    told: Condvar,
}

impl Shared {
    fn slip(&self) -> MutexGuard<'_, Slip> {
        self.slip.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The window's end: says when a page wants a gamepad, and takes what was
/// read.
pub struct Pads {
    shared: Arc<Shared>,
    /// Called from the thread when there is a new state to take.
    wake: Option<Box<dyn Fn() + Send>>,
    /// What the thread was last asked for.
    asked: Option<u64>,
}

impl Pads {
    /// No thread is started before a page wants a gamepad.
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        Self {
            shared: Arc::new(Shared::default()),
            wake: Some(Box::new(wake)),
            asked: None,
        }
    }

    /// The turn of the page that is shown and may have a gamepad, or
    /// `None`. A new turn starts over: its page is told of nothing until a
    /// button is pressed in it.
    pub fn want(&mut self, turn: Option<u64>) {
        if turn == self.asked {
            return;
        }
        self.asked = turn;
        {
            let mut slip = self.shared.slip();
            slip.want = turn;
            slip.new = None;
        }
        self.shared.told.notify_one();
        if turn.is_none() || !device::ANY {
            return;
        }
        if let Some(wake) = self.wake.take() {
            let shared = self.shared.clone();
            // Without the thread the page has no gamepad, as on a system
            // where none is read.
            let _ = std::thread::Builder::new()
                .name("vy-pads".into())
                .spawn(move || watch(&shared, &*wake));
        }
    }

    /// What was read since the last take, if anything changed.
    pub fn take(&mut self) -> Option<Read> {
        self.asked?;
        self.shared.slip().new.take()
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        self.shared.slip().closed = true;
        self.shared.told.notify_one();
    }
}

/// The thread: asleep until a page wants a gamepad, then one look after
/// the other for as long as the same page does.
fn watch(shared: &Shared, wake: &dyn Fn()) {
    loop {
        let turn = {
            let mut slip = shared.slip();
            loop {
                if slip.closed {
                    return;
                }
                if let Some(turn) = slip.want {
                    break turn;
                }
                slip = shared.told.wait(slip).unwrap_or_else(|e| e.into_inner());
            }
        };
        let mut watch = Watch::default();
        let mut devices = device::Devices::new();
        let mut look_at = [Instant::now(); SLOTS];
        let mut last = [0; 4];
        loop {
            let mut now: State = last;
            for (i, next) in look_at.iter_mut().enumerate() {
                let at = Instant::now();
                if at < *next {
                    continue;
                }
                let state = devices.read(i);
                if state.is_none() {
                    *next = at + LOOK;
                }
                if let Some(state) = watch.feed(i, state) {
                    now = state;
                }
            }
            // With no gamepad there, until a place is looked in again.
            let rest = look_at
                .iter()
                .map(|next| next.saturating_duration_since(Instant::now()))
                .min()
                .map_or(EVERY, |until| until.max(EVERY));
            {
                let mut slip = shared.slip();
                if slip.closed || slip.want != Some(turn) {
                    break;
                }
                if now != last {
                    let before = slip.new.map_or(0, |r| r.pressed);
                    let read = Read {
                        turn,
                        state: now,
                        pressed: before | (now[0] & !last[0]),
                    };
                    last = now;
                    // Not taken since the last one: the window has been
                    // woken already, and takes this one instead.
                    let waits = slip.new.replace(read).is_some();
                    drop(slip);
                    if !waits {
                        wake();
                    }
                }
            }
            // Told at once when the page is another or the window closes.
            let slip = shared.slip();
            if !slip.closed && slip.want == Some(turn) {
                let _ = shared.told.wait_timeout(slip, rest);
            }
        }
    }
}

/// XInput's own order of the buttons, as the `PAD` bit of each.
#[cfg(any(windows, test))]
const XINPUT_BUTTONS: [(u16, i32); 14] = [
    (0x0001, pad::UP),
    (0x0002, pad::DOWN),
    (0x0004, pad::LEFT),
    (0x0008, pad::RIGHT),
    (0x0010, pad::START),
    (0x0020, pad::SELECT),
    (0x0040, pad::LEFT_STICK),
    (0x0080, pad::RIGHT_STICK),
    (0x0100, pad::LEFT_SHOULDER),
    (0x0200, pad::RIGHT_SHOULDER),
    (0x1000, pad::SOUTH),
    (0x2000, pad::EAST),
    (0x4000, pad::WEST),
    (0x8000, pad::NORTH),
];

/// A state as XInput gives it: `sticks` is left x, y, right x, y with y
/// upwards.
#[cfg(any(windows, test))]
fn from_xinput(buttons: u16, left: u8, right: u8, sticks: [i16; 4]) -> State {
    let down = XINPUT_BUTTONS
        .iter()
        .filter(|(b, _)| buttons & b != 0)
        .fold(0, |all, (_, bit)| all | bit);
    let [lx, ly, rx, ry] = sticks.map(|v| f32::from(v) / 32767.0);
    let part = |v: u8| f32::from(v) / 255.0;
    [
        down,
        stick(lx, -ly),
        stick(rx, -ry),
        triggers(part(left), part(right)),
    ]
}

#[cfg(windows)]
mod device {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    use windows_sys::Win32::UI::Input::XboxController::XINPUT_STATE;

    /// Whether this system's gamepads are read at all.
    pub const ANY: bool = true;

    type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

    /// XInput, looked up when it is first wanted and not when the client
    /// starts: a Windows without it runs the client all the same.
    fn get_state() -> Option<GetState> {
        static FOUND: std::sync::OnceLock<Option<GetState>> = std::sync::OnceLock::new();
        *FOUND.get_or_init(|| {
            let name: Vec<u16> = "xinput1_4.dll\0".encode_utf16().collect();
            // SAFETY: `name` ends with a zero and outlives the call; only
            // the system's own folder is searched.
            let library = unsafe {
                LoadLibraryExW(
                    name.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            };
            if library.is_null() {
                return None;
            }
            // SAFETY: the library is loaded and is never let go, and the
            // name ends with a zero.
            let f = unsafe { GetProcAddress(library, c"XInputGetState".as_ptr().cast()) }?;
            // SAFETY: `XInputGetState` has this signature in every version
            // of XInput.
            Some(unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, GetState>(f)
            })
        })
    }

    pub struct Devices;

    impl Devices {
        pub fn new() -> Self {
            Self
        }

        pub fn read(&mut self, i: usize) -> Option<super::State> {
            let get = get_state()?;
            // SAFETY: a plain structure of numbers, for which zeros are a
            // value.
            let mut state: XINPUT_STATE = unsafe { std::mem::zeroed() };
            // SAFETY: `state` is a valid place for the answer, and any
            // index is allowed: one without a gamepad gives an error.
            if unsafe { get(i as u32, &mut state) } != 0 {
                return None;
            }
            let p = state.Gamepad;
            Some(super::from_xinput(
                p.wButtons,
                p.bLeftTrigger,
                p.bRightTrigger,
                [p.sThumbLX, p.sThumbLY, p.sThumbRX, p.sThumbRY],
            ))
        }
    }
}

/// A joystick device as Linux gives it: eight bytes for each change, the
/// first of them the whole state, in the order of the Xbox driver.
#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Copy)]
struct Joystick {
    /// Which `PAD` button each of the driver's is.
    order: &'static [i32],
    buttons: i32,
    axes: [i16; 8],
}

#[cfg(any(target_os = "linux", test))]
impl Joystick {
    /// The driver's buttons in their order; the one in the middle is the
    /// system's and no page's.
    const BUTTONS: [i32; 11] = [
        pad::SOUTH,
        pad::EAST,
        pad::WEST,
        pad::NORTH,
        pad::LEFT_SHOULDER,
        pad::RIGHT_SHOULDER,
        pad::SELECT,
        pad::START,
        0,
        pad::LEFT_STICK,
        pad::RIGHT_STICK,
    ];

    /// The same of Sony's driver, which has the two triggers as buttons too:
    /// they are read from their axes, as the others' are.
    const SONY_BUTTONS: [i32; 13] = [
        pad::SOUTH,
        pad::EAST,
        pad::NORTH,
        pad::WEST,
        pad::LEFT_SHOULDER,
        pad::RIGHT_SHOULDER,
        0,
        0,
        pad::SELECT,
        pad::START,
        0,
        pad::LEFT_STICK,
        pad::RIGHT_STICK,
    ];

    /// A gamepad of the maker `vendor`, as the system writes its number.
    fn of(vendor: &str) -> Self {
        let mut axes = [0; 8];
        // A trigger let go is at the far end of its axis, not its middle.
        axes[2] = -32767;
        axes[5] = -32767;
        Self {
            order: if vendor.trim() == "054c" {
                &Self::SONY_BUTTONS
            } else {
                &Self::BUTTONS
            },
            buttons: 0,
            axes,
        }
    }

    /// One change: time in four bytes, a value in two, its type and number.
    fn change(&mut self, e: [u8; 8]) {
        let value = i16::from_le_bytes([e[4], e[5]]);
        let number = usize::from(e[7]);
        // Bit 7 marks the state the device starts with.
        match e[6] & 0x7F {
            1 => {
                if let Some(bit) = self.order.get(number) {
                    if value != 0 {
                        self.buttons |= bit;
                    } else {
                        self.buttons &= !bit;
                    }
                }
            }
            2 => {
                if let Some(axis) = self.axes.get_mut(number) {
                    *axis = value;
                }
            }
            _ => {}
        }
    }

    fn state(&self) -> State {
        let mut buttons = self.buttons;
        let mut cross = |axis: usize, less: i32, more: i32| match self.axes[axis] {
            v if v < -16_000 => buttons |= less,
            v if v > 16_000 => buttons |= more,
            _ => {}
        };
        cross(6, pad::LEFT, pad::RIGHT);
        cross(7, pad::UP, pad::DOWN);
        let part = |i: usize| f32::from(self.axes[i]) / 32767.0;
        [
            buttons,
            stick(part(0), part(1)),
            stick(part(3), part(4)),
            triggers((part(2) + 1.0) / 2.0, (part(5) + 1.0) / 2.0),
        ]
    }
}

#[cfg(target_os = "linux")]
mod device {
    use std::io::{ErrorKind, Read};
    use std::os::unix::fs::OpenOptionsExt;

    /// Whether this system's gamepads are read at all.
    pub const ANY: bool = true;

    /// `O_NONBLOCK`: a read without a change says so and does not wait.
    const NONBLOCK: i32 = 0o4000;

    /// The most changes taken in one look: a device that never stops
    /// talking does not keep the thread.
    const MOST: usize = 256;

    pub struct Devices {
        open: [Option<(std::fs::File, super::Joystick)>; super::SLOTS],
    }

    impl Devices {
        pub fn new() -> Self {
            Self {
                open: Default::default(),
            }
        }

        pub fn read(&mut self, i: usize) -> Option<super::State> {
            let place = &mut self.open[i];
            if place.is_none() {
                let file = std::fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(NONBLOCK)
                    .open(format!("/dev/input/js{i}"))
                    .ok()?;
                let vendor = format!("/sys/class/input/js{i}/device/id/vendor");
                let vendor = std::fs::read_to_string(vendor).unwrap_or_default();
                *place = Some((file, super::Joystick::of(&vendor)));
            }
            let (file, stick) = place.as_mut()?;
            for _ in 0..MOST {
                let mut e = [0; 8];
                match file.read(&mut e) {
                    Ok(8) => stick.change(e),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    // Taken out, or no joystick at all.
                    _ => {
                        *place = None;
                        return None;
                    }
                }
            }
            Some(stick.state())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod device {
    /// Whether this system's gamepads are read at all.
    pub const ANY: bool = false;

    pub struct Devices;

    impl Devices {
        pub fn new() -> Self {
            Self
        }

        pub fn read(&mut self, _: usize) -> Option<super::State> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REST_STATE: State = [0; 4];

    fn down(buttons: i32) -> State {
        [buttons, 0, 0, 0]
    }

    /// SPEC-L.33.3, SPEC-L.33.4: nothing before a button is pressed, not
    /// by one held since before, and the gamepad last pressed is the one.
    #[test]
    fn spec_l_33_3_the_pad_last_pressed_is_the_pages() {
        let mut w = Watch::default();
        let moved = [0, pad::stick(9000, 0), 0, 0];
        assert_eq!(w.feed(0, Some(moved)), None, "a stick is no press");
        assert_eq!(w.feed(1, Some(down(pad::EAST))), None, "held since before");
        assert_eq!(w.feed(1, Some(down(pad::EAST))), None);
        assert_eq!(w.feed(0, Some(down(pad::SOUTH))), Some(down(pad::SOUTH)));
        assert_eq!(w.feed(0, Some(moved)), Some(moved));
        assert_eq!(w.feed(1, Some(REST_STATE)), None);
        assert_eq!(w.feed(1, Some(down(pad::EAST))), Some(down(pad::EAST)));
        assert_eq!(w.feed(0, Some(moved)), None, "the other one's turn");
        // Taken out: at rest, and nobody's until a button is pressed.
        assert_eq!(w.feed(0, None), None);
        assert_eq!(w.feed(1, None), Some(REST_STATE));
        assert_eq!(w.feed(1, Some(down(pad::EAST))), None);
        assert_eq!(
            w.feed(1, Some(down(pad::EAST | pad::UP))),
            Some(down(pad::EAST | pad::UP))
        );
    }

    /// SPEC-L.33.6, SPEC-11.3.14: a worn stick rests at 0, and what is
    /// outside its rest starts from 0 and reaches all the way.
    #[test]
    fn spec_l_33_6_a_worn_stick_rests() {
        assert_eq!(stick(0.1, -0.1), 0);
        assert_eq!(stick(REST, 0.0), 0);
        assert_eq!(stick(f32::NAN, 0.0), 0);
        let (x, y) = pad::halves(stick(REST + 0.01, 0.0));
        assert!(x > 0 && x < 600 && y == 0, "{x}, {y}");
        assert_eq!(pad::halves(stick(1.0, 0.0)), (pad::FULL, 0));
        assert_eq!(pad::halves(stick(0.0, -1.0)), (0, -pad::FULL));
        // In a corner no farther than all the way.
        let (x, y) = pad::halves(stick(1.0, 1.0));
        assert!((x - 23_221).abs() <= 1 && x == y, "{x}, {y}");
        // In 127 steps, and no finer: what this gamepad's own parts give
        // is not the page's to know.
        let mut seen: Vec<i32> = (0..=10_000)
            .map(|i| pad::halves(stick(i as f32 / 10_000.0, 0.0)).0)
            .collect();
        seen.dedup();
        assert_eq!(seen.len(), 128);
        assert_eq!(pad::halves(triggers(0.04, 1.0)), (0, pad::FULL));
        let (left, _) = pad::halves(triggers(0.5, 0.0));
        assert!(left > 15_000 && left < 16_000, "{left}");
    }

    /// SPEC-L.33.1: XInput's bits, with its sticks turned to y down.
    #[test]
    fn spec_l_33_1_xinput_is_put_in_the_tables_order() {
        assert_eq!(from_xinput(0, 0, 0, [0; 4]), REST_STATE);
        let all = from_xinput(0xF3FF, 0, 0, [0; 4]);
        assert_eq!(all[0], pad::BUTTONS);
        assert_eq!(from_xinput(0x0C00, 0, 0, [0; 4])[0], 0, "no such buttons");
        assert_eq!(from_xinput(0x1000, 0, 0, [0; 4])[0], pad::SOUTH);
        assert_eq!(from_xinput(0x0010, 0, 0, [0; 4])[0], pad::START);
        let s = from_xinput(0, 255, 0, [0, i16::MAX, i16::MIN, 0]);
        assert_eq!(pad::halves(s[1]), (0, -pad::FULL), "up is less");
        assert_eq!(pad::halves(s[2]), (-pad::FULL, 0));
        assert_eq!(pad::halves(s[3]), (pad::FULL, 0));
    }

    /// SPEC-L.33.1: a joystick device's changes add up to a state.
    #[test]
    fn spec_l_33_1_a_joysticks_changes_are_a_state() {
        let mut j = Joystick::of("045e");
        assert_eq!(j.state(), REST_STATE, "the triggers rest at the end");
        let change = |value: i16, kind: u8, number: u8| {
            let v = value.to_le_bytes();
            [1, 2, 3, 4, v[0], v[1], kind, number]
        };
        j.change(change(1, 0x81, 0));
        j.change(change(1, 1, 7));
        j.change(change(1, 1, 8));
        j.change(change(1, 1, 200));
        j.change(change(-32767, 2, 7));
        j.change(change(32767, 2, 0));
        j.change(change(32767, 2, 5));
        j.change(change(5, 2, 200));
        j.change(change(5, 9, 0));
        let s = j.state();
        assert_eq!(s[0], pad::SOUTH | pad::START | pad::UP);
        assert_eq!(pad::halves(s[1]), (pad::FULL, 0));
        assert_eq!(pad::halves(s[3]), (0, pad::FULL));
        j.change(change(0, 1, 0));
        j.change(change(0, 2, 7));
        assert_eq!(j.state()[0], pad::START);
    }

    /// SPEC-11.3.14: Sony's driver counts its buttons in another order.
    #[test]
    fn spec_11_3_14_sonys_buttons_are_in_their_own_order() {
        let pressed = |vendor: &str, number: u8| {
            let mut j = Joystick::of(vendor);
            j.change([0, 0, 0, 0, 1, 0, 1, number]);
            j.state()[0]
        };
        for (number, sony, other) in [
            (0, pad::SOUTH, pad::SOUTH),
            (2, pad::NORTH, pad::WEST),
            (3, pad::WEST, pad::NORTH),
            (6, 0, pad::SELECT),
            (7, 0, pad::START),
            (8, pad::SELECT, 0),
            (9, pad::START, pad::LEFT_STICK),
            (12, pad::RIGHT_STICK, 0),
        ] {
            assert_eq!(pressed("054c\n", number), sony, "Sony's {number}");
            assert_eq!(pressed("045e\n", number), other, "{number}");
            assert_eq!(pressed("", number), other, "unknown {number}");
        }
    }

    /// The thread sleeps while no page wants a gamepad and ends with the
    /// window, and a turn that is over leaves nothing to take.
    #[test]
    fn the_thread_follows_the_window() {
        let mut pads = Pads::new(|| {});
        assert_eq!(pads.take(), None);
        pads.want(Some(1));
        let read = Read {
            turn: 1,
            state: down(1),
            pressed: 1,
        };
        pads.shared.slip().new = Some(read);
        assert_eq!(pads.take(), Some(read));
        assert_eq!(pads.take(), None);
        pads.shared.slip().new = Some(read);
        pads.want(Some(2));
        assert_eq!(pads.take(), None, "read in another turn");
        pads.want(None);
        assert_eq!(pads.take(), None);
        let shared = Arc::downgrade(&pads.shared);
        drop(pads);
        let by = Instant::now() + Duration::from_secs(5);
        while shared.strong_count() > 0 {
            assert!(Instant::now() < by, "the thread is still there");
            std::thread::sleep(EVERY);
        }
    }
}
