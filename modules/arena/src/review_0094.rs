//! Granskning 0094 (PR 51, Arena 21): the slide asked for with two quick
//! presses of the duck, and the bike that goes sideways, on the page
//! against the room; tried by someone who did not write them. A test
//! that is red on the branch as reviewed is ignored and names its
//! finding in `docs/reviews/0094-cykelglid.md`.

use crate::client::Client;
use crate::sound::{cue, ground};
use arena_rules::geo::{Body, M, P, STAND};
use arena_rules::maps::MAPS;
use arena_rules::motion::{Motion, SLIDE_MS, SPRINT_SPEED};
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, want_of, wire, Phase, Setup, State, FREEZE};

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden with one player and no bots, and its answers to a
/// page (as the author's `tests20`).
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn new() -> Room {
        let mut room = State::new();
        room.open(94);
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::LAST,
                    map: staden(),
                    bots: 1,
                    fill: false,
                    takeover: false,
                }),
            )
            .unwrap();
        Room { room, slot }
    }

    /// The page asks at `now`, the room (its clock the page's less five
    /// seconds) takes it 20 ms later and answers, and the answer comes
    /// 20 ms after that: the page's clock then.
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

    /// Trips until the game is on, and the page has its word.
    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        now
    }

    /// The player stands where it can sprint `ms` east with nothing in
    /// its way, facing east, and the page has the room's word for it (as
    /// `tests20`).
    fn at_an_open_run(&mut self, c: &mut Client, now: i64, ms: i64) -> i64 {
        let g = self.room.ground();
        let dir = 64u8;
        let w = self.room.fig[self.slot].weapon();
        let m = Motion {
            sprint: true,
            ..Motion::REST
        };
        let want = m.want(0, w, want_of(w, dir, true, false, false, false));
        let far = i64::from(weapons::get(w).speed) * i64::from(SPRINT_SPEED) / 1000 * ms;
        let map = &MAPS[usize::from(staden())];
        let mut found = None;
        'all: for j in 0..(map.hy / (2 * M)) {
            for i in 0..(map.hx / (2 * M)) {
                let p = (-map.hx + 3 * M + 4 * i * M, -map.hy + 3 * M + 4 * j * M);
                let b = g.stand(p, 0);
                if b.z == 0 && g.fits(p, 0, STAND) {
                    let e = g.walk(b, &want, ms + 1_000);
                    let d = arena_rules::geo::dist2(b.p, e.p);
                    if !e.air && e.z == 0 && d >= (far * 15 / 10).pow(2) {
                        found = Some(p);
                        break 'all;
                    }
                }
            }
        }
        let p = found.expect("an open run on Staden");
        let yaw = u16::from(dir) << 8;
        self.room.place_on(self.slot, p, 0, yaw);
        let now = self.trip(c, now + 50);
        c.turn(f64::from(yaw) - c.yaw, 0.0);
        now
    }

    /// The player on a bike, facing north (yaw 0) in an open square of
    /// flat ground 14 m across, `from` (metres east and north) off its
    /// middle; the page has the room's word for it.
    fn riding_in_the_open(&mut self, c: &mut Client, now: i64, from: (i32, i32)) -> (i64, P) {
        let d = *self
            .room
            .drops
            .iter()
            .find(|d| d.lies() && d.weapon == gear::BIKE)
            .unwrap();
        self.room.place_on(self.slot, (d.p.0, d.p.1), d.p.2, 0);
        let mut now = self.trip(c, now + 50);
        assert!(c.pick_up(now));
        now = self.trip(c, now + 50);
        assert!(c.riding());
        let g = self.room.ground();
        let map = &MAPS[usize::from(staden())];
        let open = |p: P| {
            (-14..=14).all(|i| {
                (-14..=14).all(|j| {
                    let q = (p.0 + i * M / 2, p.1 + j * M / 2);
                    g.stand(q, 0).z == 0 && g.fits(q, 0, STAND)
                })
            })
        };
        let mut found = None;
        'all: for j in 0..(map.hy / M) {
            for i in 0..(map.hx / M) {
                let p = (-map.hx + 7 * M + 2 * i * M, -map.hy + 7 * M + 2 * j * M);
                if open(p) {
                    found = Some(p);
                    break 'all;
                }
            }
        }
        let mid = found.expect("an open square on Staden");
        let p = (mid.0 + from.0 * M, mid.1 + from.1 * M);
        self.room.place_on(self.slot, p, 0, 0);
        assert!(self.room.fig[self.slot].riding());
        // The page faces that way before it asks: its aim is the room's.
        c.turn(-c.yaw, 0.0);
        now = self.trip(c, now + 50);
        now = self.trip(c, now + 50);
        assert_eq!(self.room.fig[self.slot].yaw, 0);
        (now, p)
    }

    /// `n` frames of 16 ms with the keys at `go` and the mouse turned
    /// `turn` (65 536ths of a turn) a frame, as the page has them: a
    /// question asked as soon as none is on its way, taken by the room
    /// and answered three frames later (48 ms). What was to be heard.
    fn frames(
        &mut self,
        c: &mut Client,
        mut now: i64,
        n: usize,
        go: (i32, i32),
        turn: f64,
    ) -> (i64, Vec<usize>) {
        let mut heard = Vec::new();
        let mut asked: Option<(i64, Vec<u8>)> = None;
        for _ in 0..n {
            now += 16;
            if asked.as_ref().is_some_and(|(at, _)| now - at >= 48) {
                let (at, q) = asked.take().unwrap();
                self.room.advance((at - 5_000 + 20).max(self.room.t));
                let slot = self.slot;
                let room = &mut self.room;
                assert!(wire::read_ask(&q, |i| room.input(slot, i)));
                let mut view = [0u8; wire::MAX_VIEW];
                let m = wire::write_view(&self.room, slot as u8, &mut view);
                assert!(c.answer(&view[..m], at, now));
            }
            c.turn(turn, 0.0);
            c.keys(now, go, false, false, false, false);
            c.place(now, 16.0);
            heard.extend(c.cues.drain(..).map(|q| q.kind));
            if asked.is_none() {
                let mut q = [0u8; wire::MAX_ASK];
                let k = c.ask(now, &mut q);
                asked = Some((now, q[..k].to_vec()));
            }
        }
        (now, heard)
    }
}

/// Whether `kind` is a bike's tyres heard skidding: the squeal, or on
/// grass and sand the slide's scrape.
fn skid(kind: usize) -> bool {
    kind == cue::SCREECH || (cue::SKID..cue::SKID + ground::COUNT).contains(&kind)
}

/// The page's half of the owner's first wish, from the page's own keys
/// (`Page::pressed`, act `DUCK`): two presses of the duck 96 ms apart in
/// a run are a slide on the page at once and in the room; two 352 ms
/// apart are a duck and a duck. (The branch's tests call
/// `Client::ask_slide` themselves; only the case `glid` goes through the
/// page's count of the presses.)
#[test]
fn review_0094_two_presses_within_0_3_s_slide_and_slower_ones_do_not() {
    use crate::keys::act;
    use vy_sdk::App;
    vy_sdk::mock::reset();
    crate::skar_tests::hand_over();
    vy_sdk::mock::with(|h| {
        h.caps.net = true;
        h.caps.storage = true;
    });
    let mut page = crate::Page::init(
        vy_sdk::Window {
            width: 1280.0,
            height: 800.0,
            scale: 1.0,
        },
        3,
    )
    .unwrap();
    let mut r = Room::new();
    let now = r.playing(&mut page.client);
    let mut now = r.at_an_open_run(&mut page.client, now, 1_500);
    // A frame: what the page does with the keys held.
    let frame = |page: &mut crate::Page, now: i64, duck: bool| {
        page.client.keys(now, (1, 0), false, duck, false, false);
        page.client.place(now, 16.0);
    };
    for _ in 0..6 {
        now += 16;
        frame(&mut page, now, false);
    }
    now = r.trip(&mut page.client, now);
    // Quick: pressed, held three frames, let go two, pressed again.
    let mut slid_at = None;
    for k in 0..12 {
        now += 16;
        let duck = matches!(k, 0..=3 | 6..);
        if k == 0 || k == 6 {
            page.pressed(act::DUCK, now);
        }
        frame(&mut page, now, duck);
        let room = page.client.room_now(now);
        let sliding = page.client.my_motion(room).sliding_at(room);
        assert_eq!(sliding, k >= 6, "frame {k}");
        if k == 6 {
            slid_at = Some(room);
        }
    }
    for _ in 0..4 {
        now += 40;
        frame(&mut page, now, true);
        now = r.trip(&mut page.client, now);
    }
    let slid_at = slid_at.unwrap();
    assert!(r.room.fig[r.slot].motion.sliding_at(slid_at + 10));
    // The slide over, the duck let go, a run: slow presses.
    for k in 0..(SLIDE_MS + 600) / 16 {
        now += 16;
        frame(&mut page, now, false);
        if k % 3 == 2 {
            now = r.trip(&mut page.client, now);
        }
    }
    let first = now + 16;
    for k in 0..30 {
        now += 16;
        let press = k == 0 || k == 22;
        let duck = matches!(k, 0..=3 | 22..);
        if press {
            page.pressed(act::DUCK, now);
        }
        frame(&mut page, now, duck);
        let room = page.client.room_now(now);
        assert!(
            !page.client.my_motion(room).sliding_at(room),
            "frame {k}, {} ms after the first press",
            now - first
        );
    }
    for _ in 0..4 {
        now += 40;
        frame(&mut page, now, true);
        now = r.trip(&mut page.client, now);
    }
    let room = page.client.room_now(now);
    assert!(!r.room.fig[r.slot].motion.sliding_at(room));
    assert!(r.room.fig[r.slot].body(r.room.t).ducked);
}

/// Fynd 4. The page counts the presses of the duck from the key events
/// but says them with the duck it sees held at its frames. When the
/// second press comes after a let-go in the same frame (a frame of
/// 50 ms or more, or a quick hand), both frames see the duck held: no
/// move lets it go, the press is not a press (`duck && !self.duck`), and
/// the slide the player asked for is lost on the page and in the room.
#[test]
#[ignore = "granskning 0094, fynd 4"]
fn review_0094_a_second_press_after_a_let_go_in_the_same_frame_slides() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let mut now = r.at_an_open_run(&mut c, now, 1_500);
    for _ in 0..6 {
        now += 16;
        c.keys(now, (1, 0), false, false, false, false);
        c.place(now, 16.0);
    }
    now = r.trip(&mut c, now);
    // The first press, seen held.
    now += 16;
    c.keys(now, (1, 0), false, true, false, false);
    c.place(now, 16.0);
    // Let go and pressed again before the next frame: what
    // `Page::pressed` does for the second press.
    c.ask_slide();
    now += 50;
    c.keys(now, (1, 0), false, true, false, false);
    c.place(now, 50.0);
    let room = c.room_now(now);
    assert!(
        c.my_motion(room).sliding_at(room),
        "the second press 50 ms after the first: {:?}",
        c.my_motion(room)
    );
}

/// Fynd 2. The room tells back from sideways on a bike by the way the
/// figure faces when the move is taken (`State::moved_as`), and the moves
/// of a question are taken before its aim: a move made after a turn the
/// room has not heard of is judged by the aim of the question before.
/// A strafe is 90 degrees from forward and back begins at 112.5, so a
/// turn of more than 22.5 degrees between two questions (225 degrees a
/// second when an answer takes 100 ms, as questions go one at a time)
/// makes a strafe to the side the mouse turns a ride back, at half the
/// speed, while the page shows it at full speed: 1.2 m apart after
/// 0.3 s here. Without the turn the two agree.
#[test]
fn review_0094_a_strafe_on_a_bike_in_a_quick_turn_goes_as_the_page_shows() {
    let far = |a: Body, b: Body| {
        let (dx, dy) = (f64::from(a.p.0 - b.p.0), f64::from(a.p.1 - b.p.1));
        (dx * dx + dy * dy).sqrt() / f64::from(M)
    };
    for turn in [0.0, 30.0] {
        let mut r = Room::new();
        let mut c = Client::new();
        let now = r.playing(&mut c);
        let (now, _) = r.riding_in_the_open(&mut c, now, (0, 0));
        // The mouse turned right since the last question, and D pressed:
        // a strafe to the right of the way the player now faces.
        c.turn(turn / 360.0 * 65_536.0, 0.0);
        c.keys(now, (0, 1), false, false, false, false);
        let t = c.room_now(now) + 300;
        let shown = c.my_body(t);
        r.trip(&mut c, now);
        r.room.advance(t);
        let room = r.room.body_at(r.slot, t);
        let off = far(shown, room);
        assert!(
            off < 0.01,
            "turned {turn} degrees: the page shows the rider {off:.2} m from where the room has it"
        );
    }
}

/// What the owner asked for, on the page: a rider who strafes at full
/// speed hears its tyres squeal every 0.6 s, and its bike roll each
/// half turn of the cranks (2.2 m). In 1.3 s (10.5 m): three squeals
/// (at 0, 0.6 and 1.2 s) and four or five rolls.
#[test]
fn review_0094_a_strafe_on_a_bike_squeals_every_0_6_s() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let (now, _) = r.riding_in_the_open(&mut c, now, (-6, 0));
    let (_, heard) = r.frames(&mut c, now, 82, (0, 1), 0.0);
    let squeals = heard.iter().filter(|&&k| skid(k)).count();
    let rolls = heard.iter().filter(|&&k| k == cue::RIDE).count();
    assert_eq!(squeals, 3, "squeals in 1.3 s of strafe");
    assert!((4..=5).contains(&rolls), "rolls: {rolls}");
}

/// Fynd 3. The squeal is the bike's speed across the way the player
/// faces, the speed smoothed over 80 ms (`Pace::vel`) and the way it
/// faces as the mouse has it this frame. A rider going forward who turns
/// the mouse at 300 degrees a second (a corner taken in a third of a
/// second) has its speed that much behind its aim: more than 3 m/s
/// across, and it squeals as a strafe does, with no key to the side
/// pressed: from about 250 degrees a second. (Another rider's squeal is
/// the same sum, with its aim as each answer brings it; not tried here.)
#[test]
fn review_0094_a_rider_turning_forward_does_not_squeal() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let (now, _) = r.riding_in_the_open(&mut c, now, (0, -5));
    // Forward for half a second, its speed settled; then forward with
    // the mouse turning right 300 degrees a second for 0.4 s.
    let (now, heard) = r.frames(&mut c, now, 32, (1, 0), 0.0);
    assert!(!heard.iter().any(|&k| skid(k)), "straight on");
    let turn = 300.0 * 0.016 / 360.0 * 65_536.0;
    let (_, heard) = r.frames(&mut c, now, 25, (1, 0), turn);
    let squeals = heard.iter().filter(|&&k| skid(k)).count();
    assert_eq!(squeals, 0, "a turn forward, no key to the side");
}

/// Fynd 5, measured. The rider is drawn with its head where the room
/// has the ball it is hit in (`rig::ride` puts it 1.62 m up, over the
/// figure's middle, as `shot::UP`). Strafing at full speed it is drawn
/// turned 0.63 radians towards where it goes and leaning 0.18 in
/// (`Three::figure`, the most of each): the head goes over a quarter of
/// a metre to the side, out of the ball (16 cm). A shot at the head as
/// drawn meets neither the ball nor the body (whose top is 1.42 m).
#[test]
fn review_0094_a_rider_drawn_drifting_has_its_head_out_of_its_ball() {
    use crate::math::{at, len, mul, sub, turn_y, turn_z};
    use crate::rig::{pose, Hold, Stance};
    let p = pose(&Stance {
        speed: 8.0,
        heading: 0.0,
        stride: 0.5,
        low: 0.0,
        air: 0.0,
        rise: 0.0,
        landed: 10_000.0,
        pitch: 0.0,
        hold: Hold::Bike,
        fired: 10_000.0,
        hurt: 10_000.0,
        reloading: false,
        out: -1.0,
        t: 0.0,
        sprint: 0.0,
        slide: 0.0,
    });
    let head = at(&p.parts[2].1, [0.0, 0.13, 0.0]);
    let ball = [0.0, 1.62, 0.0];
    let r = arena_rules::shot::HEAD_R as f32 / M as f32;
    let still = len(sub(head, ball));
    assert!(still < r, "upright: {still:.2} m from the ball's middle");
    // Sideways at full speed: `heading` a quarter turn, `much` 1. (As the
    // branch drew it, about the feet; since the review about the head,
    // `rig::bike::HEAD_UP`, and turned 0.4 radians at the most.)
    let (drift, lean) = (0.4 * core::f32::consts::FRAC_PI_2, 0.18);
    let drawn = at(&mul(&turn_y(drift), &turn_z(-lean)), head);
    let off = len(sub(drawn, ball));
    assert!(
        off > r + 0.1,
        "drifting: the head at {drawn:?}, {off:.2} m from the ball's middle"
    );
    let up = [0.0, crate::rig::bike::HEAD_UP, 0.0];
    let about_head = mul(
        &mul(&crate::math::shift(up), &mul(&turn_y(0.4), &turn_z(-lean))),
        &crate::math::shift(crate::math::scale(up, -1.0)),
    );
    let drawn = at(&about_head, head);
    let off = len(sub(drawn, ball));
    assert!(
        off < r,
        "drifting about the head: {off:.2} m from the ball's middle"
    );
}
