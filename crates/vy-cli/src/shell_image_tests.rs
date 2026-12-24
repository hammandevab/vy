//! What the tab and the window hold of a page's decoded images
//! (SPEC-9.3.11, review 0196): the page here has more of them than there is
//! room for, and shows one after another.

use std::time::{Duration, Instant};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::page::LoadedPage;
use vy_shell::shell::{hid, Shell};

const TIMEOUT: Duration = Duration::from_secs(120);
/// Five of 64 MB each: one more than there is room for.
const SIDE: u32 = 4096;
const COLOURS: [[u8; 3]; 5] = [
    [200, 0, 0],
    [0, 200, 0],
    [0, 0, 200],
    [200, 200, 0],
    [0, 200, 200],
];

/// A picture of one colour, a bit a pixel.
fn plain(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, SIDE, SIDE);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::One);
    enc.set_palette(rgb.to_vec());
    let mut w = enc.write_header().unwrap();
    w.write_image_data(&vec![0; (SIDE * SIDE / 8) as usize])
        .unwrap();
    w.finish().unwrap();
    out
}

/// A page that shows its first four resources beside each other, and the
/// four from the next one on at each key.
fn page() -> LoadedPage {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "dl_begin" (func $begin (result i32)))
            (import "vy" "dl_end" (func $end (result i32)))
            (import "vy" "dl_image" (func $image (param f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "request_frame" (func $more))
            (memory (export "memory") 1)
            (global $n (mut i32) (i32.const 0))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                call $more
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (local $i i32)
                (drop (call $begin))
                (loop $next
                    (drop (call $image
                        (f32.mul (f32.convert_i32_s (local.get $i)) (f32.const 64))
                        (f32.const 0) (f32.const 64) (f32.const 64)
                        (i32.add (i32.const 1) (i32.rem_u
                            (i32.add (global.get $n) (local.get $i)) (i32.const 5)))
                        (i32.const 0)))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $next (i32.lt_s (local.get $i) (i32.const 4))))
                (drop (call $end))
                i32.const 1)
            (func (export "vy_event") (param $k i32) (param i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get $k) (i32.const 5)) (then
                    (global.set $n (i32.add (global.get $n) (i32.const 1)))
                    (call $more)))
                i32.const 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    LoadedPage {
        display: "vy://bilder.example/".into(),
        origin: Some("vy://bilder.example".into()),
        sha256: vy_runtime::sha256(&wasm),
        manifest: None,
        wasm,
        resources: COLOURS
            .iter()
            .map(|c| (plain(*c), Some((SIDE, SIDE))))
            .collect(),
        trusted: false,
        restriction: None,
        unconfirmed: None,
        verdicts: Vec::new(),
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    }
}

/// The page's corner, drawn anew from the list and the images as the window
/// with a graphics card does in each of its frames.
fn shown(shell: &mut Shell) -> [u8; 3] {
    shell.set_page_layer(true);
    shell.set_page_layer(false);
    let at = shell.layout().page;
    let p = shell
        .frame()
        .pixel(at.x as u32 + 20, at.y as u32 + 20)
        .unwrap();
    [p[0], p[1], p[2]]
}

/// SPEC-9.3.11: the page goes round among five images, though the window and
/// the tab hold four at the most: each step lets go of one that is still
/// shown. Until the next frame has come the last one stands as it was.
#[test]
fn spec_9_3_11_the_window_follows_the_tab_in_what_it_lets_go() {
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab_loaded(page());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shown(&mut shell), COLOURS[0], "{:?}", shell.tab_logs(tab));
    for n in 1..=5 {
        assert!(!shell.key(hid::W, true, 0, false), "the page's key");
        shell.key(hid::W, false, 0, false);
        let deadline = Instant::now() + TIMEOUT;
        loop {
            assert!(Instant::now() < deadline, "no frame after key {n}");
            if shell.wants_tick() && !shell.tick_pending() {
                shell.tick();
            }
            let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) else {
                continue;
            };
            // What comes before the frame may be that an image is to go.
            shell.handle(m);
            let now = shown(&mut shell);
            if now == COLOURS[n % 5] {
                break;
            }
            assert_eq!(now, COLOURS[(n - 1) % 5], "between {} and {n}", n - 1);
        }
    }
    let logs = shell.tab_logs(tab);
    assert!(!logs.iter().any(|l| l.contains("E_RESOURCE")), "{logs:?}");
    shell.shutdown();
}
