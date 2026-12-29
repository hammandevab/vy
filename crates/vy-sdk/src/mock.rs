//! A host stand-in for native tests of SDK and page logic.
//!
//! `MockHost` records every import call on the current thread and enforces
//! the same refusals as `vy-runtime` (SPEC-5.3.2, SPEC-6.1.4, SPEC-6.1.6,
//! SPEC-9.3.2), returning the same status codes (SPEC-5.3.1), so a test can
//! check both what a page drew and that the SDK refused before the host had
//! to. Text is "shaped" with a fixed model:
//! every character is `size × 0.6` wide and a line is `size × 1.25` tall,
//! wrapped greedily at word boundaries. Pixels are never produced; that is
//! what `vy-cli render` and the conformance suite are for.

mod crowds;

use crate::app::App;
use crate::error::VyError;
use crate::frame::Frame;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use vy_abi::{err, fit, level, limits, m3, scene, snd, sprite, ABI_VERSION};

/// Width of one character relative to the font size in the mock's text model.
pub const CHAR_WIDTH_FACTOR: f32 = 0.6;
/// Line height relative to the font size, as in `vy-render`.
pub const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// One display-list call as the mock recorded it.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// `dl_begin`.
    Begin,
    /// `dl_end`.
    End,
    /// `dl_rect`.
    Rect {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Corner radius.
        radius: f32,
        /// `0xRRGGBBAA`.
        color: u32,
    },
    /// `dl_text`.
    Text {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Wrap width.
        max_w: f32,
        /// Style id.
        style_id: i32,
        /// The text.
        text: String,
    },
    /// `dl_image`.
    Image {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Resource id.
        resource_id: i32,
        /// Fit mode.
        fit: i32,
    },
    /// `dl_path`.
    Path {
        /// Encoded commands (SPEC-C.1.2).
        bytes: Vec<u8>,
        /// `0xRRGGBBAA`.
        color: u32,
        /// 0 = fill.
        stroke_w: f32,
    },
    /// `dl_clip_push`.
    ClipPush {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Corner radius.
        radius: f32,
    },
    /// `dl_clip_pop`.
    ClipPop,
    /// `dl_scene` (ABI 1.1): the 43 values of `SCENE` (SPEC-D.6.1).
    Scene([f32; 43]),
    /// `dl_mesh` (ABI 1.1): the model's id and the 72 bytes it read
    /// (SPEC-D.5.4).
    Mesh {
        /// The model's id.
        model: i32,
        /// Matrix, image, tint, gloss and flags as the module wrote them.
        args: [u8; 72],
    },
    /// `dl_look` (ABI 1.5): exposure, bloom, bloom_from and haze
    /// (SPEC-H.2.2).
    Look([f32; 4]),
    /// `dl_light` (ABI 1.5): at, color and reach (SPEC-H.2.3).
    Light([f32; 7]),
    /// `dl_glass` (ABI 1.5): the model's id and the 76 bytes it read
    /// (SPEC-H.2.4).
    Glass {
        /// The model's id.
        model: i32,
        /// Matrix, image, tint, gloss, opacity and flags as the module
        /// wrote them.
        args: [u8; 76],
    },
    /// `dl_shade` (ABI 1.6): the 20 bytes it read (SPEC-I.2.2).
    Shade([u8; 20]),
    /// `dl_bend` (ABI 1.9): the model's id and the bytes it read, the 72
    /// of `dl_mesh` and 48 a joint (SPEC-L.2.2).
    Bend {
        /// The model's id.
        model: i32,
        /// Matrix, image, tint, gloss, flags and the joints' matrices as
        /// the module wrote them.
        args: Vec<u8>,
    },
    /// `dl_sparks` (ABI 1.9): the bytes it read, the header's 24 and 24 a
    /// spark (SPEC-L.4.1).
    Sparks {
        /// Image, tint, cells, flags and the sparks as the module wrote
        /// them.
        args: Vec<u8>,
    },
    /// `dl_trail` (ABI 1.9): the bytes it read, the header's 20 and 20 a
    /// point (SPEC-L.4.2).
    Trail {
        /// Image, tint, flags and the points as the module wrote them.
        args: Vec<u8>,
    },
    /// `dl_grade` (ABI 1.6): saturation, contrast, warmth, vignette and
    /// sharpen (SPEC-I.2.3).
    Grade([f32; 5]),
    /// `dl_toon` (ABI 1.9): `bands` and the eleven numbers after it, in
    /// order (SPEC-L.6.2).
    Toon(u8, [f32; 11]),
    /// `dl_focus` (ABI 1.9): `distance`, `sharp`, `range`, `blur` and
    /// `size`, in order (SPEC-L.8.2).
    Focus([f32; 4], u8),
    /// `dl_air` (ABI 1.9): `base` and `falloff` (SPEC-L.12.2).
    Air([f32; 2]),
    /// `dl_sheer` (ABI 1.9): the image and `amount` (SPEC-L.26.2).
    Sheer {
        /// The image's resource id.
        image: i32,
        /// How much of the sun comes through.
        amount: f32,
    },
    /// `dl_wind` (ABI 1.9): the image, `x`, `z` and `phase`
    /// (SPEC-L.28.2).
    Wind {
        /// The image's resource id.
        image: i32,
        /// The wind along x, z and its phase.
        v: [f32; 3],
    },
    /// `dl_clouds` (ABI 1.9): the image, `scale`, `x`, `z` and `strength`
    /// (SPEC-L.30.2).
    Clouds {
        /// The image's resource id.
        image: i32,
        /// Its scale, x, z and strength.
        v: [f32; 4],
    },
    /// `dl_far` (ABI 1.9): the middle, the radius and the reach
    /// (SPEC-L.24.2).
    Far {
        /// Its middle.
        centre: [f32; 3],
        /// How far it reaches across the sun.
        radius: f32,
        /// How far it reaches along the sun.
        reach: f32,
    },
    /// `dl_mirror` (ABI 1.9): the plane and `ripple` (SPEC-L.22.2).
    Mirror {
        /// The water's plane.
        height: f32,
        /// How far the waves move what it mirrors.
        ripple: f32,
    },
    /// `dl_cut` (ABI 1.9): the image and `edge` (SPEC-L.20.2).
    Cut {
        /// The image's resource id.
        image: i32,
        /// The least alpha where a surface is there.
        edge: f32,
    },
    /// `dl_matter` (ABI 1.9): the image, the map and `glow`
    /// (SPEC-L.18.2).
    Matter {
        /// The image's resource id.
        image: i32,
        /// The map's resource id.
        map: i32,
        /// How strongly it glows.
        glow: f32,
    },
    /// `dl_many` (ABI 1.9): the model, the count and the bytes after it
    /// (SPEC-L.16.2).
    Many {
        /// The model's id.
        model: i32,
        /// The instances.
        count: i32,
        /// Image, gloss, flags and the instances as the module wrote them.
        args: Vec<u8>,
    },
    /// `dl_water` (ABI 1.9): the model and the 32 numbers after it
    /// (SPEC-L.14.2).
    Water {
        /// The model's id.
        model: i32,
        /// The matrix, colour, time and waves, in order.
        values: std::vec::Vec<f32>,
    },
    /// `dl_rim` (ABI 1.9): the image, `strength` and `width`
    /// (SPEC-L.10.2).
    Rim {
        /// The image's resource id.
        image: i32,
        /// How bright the edge is.
        strength: f32,
        /// How far in it reaches.
        width: f32,
    },
    /// `dl_relief` (ABI 1.6): the image and the depth (SPEC-I.2.4).
    Relief {
        /// The image's resource id.
        image: i32,
        /// How deep its height is.
        depth: f32,
    },
    /// `dl_sprite` (ABI 1.1).
    Sprite {
        /// Left of the destination.
        x: f32,
        /// Top of the destination.
        y: f32,
        /// Width of the destination.
        w: f32,
        /// Height of the destination.
        h: f32,
        /// Resource id.
        resource_id: i32,
        /// Source rectangle: left, top, width, height in the image's pixels.
        src: [i32; 4],
        /// Bit 0 mirrors horizontally, bit 1 vertically.
        flags: i32,
    },
    /// `dl_picture` (ABI 1.9).
    Picture {
        /// Left of the destination.
        x: f32,
        /// Top of the destination.
        y: f32,
        /// Width of the destination.
        w: f32,
        /// Height of the destination.
        h: f32,
        /// Resource id.
        resource_id: i32,
        /// Source rectangle: left, top, width, height in the image's pixels.
        src: [i32; 4],
        /// `0xRRGGBBAA`.
        tint: u32,
    },
}

/// One `sem_node` call as the mock recorded it.
#[derive(Clone, Debug, PartialEq)]
pub struct SemNode {
    /// Module-chosen id.
    pub id: i32,
    /// Parent id, 0 for roots.
    pub parent_id: i32,
    /// Role 1..=24.
    pub role: i32,
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// Text content or accessible name.
    pub text: String,
}

/// A style registered with `text_style`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Font resource id.
    pub font: i32,
    /// Size in logical pixels.
    pub size_px: f32,
    /// Weight 1..=1000.
    pub weight: i32,
    /// `0xRRGGBBAA`.
    pub color: u32,
}

/// Which capabilities the mock grants (SPEC-8.2.1); all false by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// `fetch_*`.
    pub net: bool,
    /// `state_*`.
    pub storage: bool,
    /// `clipboard_*`.
    pub clipboard: bool,
    /// `ime_*`.
    pub ime: bool,
    /// `id_sign` (ABI 1.4).
    pub identity: bool,
    /// `msg_seal` and `msg_open`, and `msg_device` without a question
    /// (ABI 1.7).
    pub messaging: bool,
}

/// A request a page has open with `fetch_begin` (SPEC-5.2.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetch {
    /// The request id `fetch_begin` returned.
    pub id: i32,
    /// `vy_abi::method`.
    pub method: i32,
    /// The URL as the page gave it.
    pub url: String,
    /// The request body.
    pub body: Vec<u8>,
    /// The response body, once the test has given one
    /// ([`MockHost::answer_fetch`]); `fetch_read` hands it out from here.
    pub answer: Option<Vec<u8>>,
    read: usize,
}

/// The recording host. Fields are public so tests can inspect and preset them.
#[derive(Debug, Default)]
pub struct MockHost {
    /// Display-list calls that were accepted, in order.
    pub ops: Vec<Op>,
    /// Semantic nodes of the current frame, in order.
    pub sem: Vec<SemNode>,
    /// `(level, message)` from `log`.
    pub logs: Vec<(i32, String)>,
    /// Refusals the host made, as it would log them: `"<import>: <code>"`.
    pub refusals: Vec<String>,
    /// Styles by id − 1.
    pub styles: Vec<Style>,
    /// `request_frame` calls.
    pub frame_requests: u32,
    /// Code passed to `exit`.
    pub exit_code: Option<i32>,
    /// Keys currently down.
    pub keys_down: Vec<i32>,
    /// IME rectangle while composition is active.
    pub ime_rect: Option<(f32, f32, f32, f32)>,
    /// `on` of every `pointer_lock` call, in order (SPEC-E.2.1).
    pub lock_calls: Vec<i32>,
    /// What `pointer_lock(1)` answers: 0, or a code such as `E_GESTURE`.
    pub lock_refusal: i32,
    /// The challenge of every `id_sign` that got an id, in order; the
    /// request's id is its place here plus one (SPEC-G.2.2).
    pub id_challenges: Vec<Vec<u8>>,
    /// True while a request waits for its `ID_SIGNED`: `id_sign` answers
    /// `E_RATE`. The mock answers nothing: a test delivers `ID_SIGNED`
    /// itself and sets this to false.
    pub id_waiting: bool,
    /// What `id_sign` answers a call that would get an id, when not 0:
    /// `E_GESTURE` for a page that asks without a press, `E_RATE` for
    /// one that has had its 30 of the minute.
    pub id_refusal: i32,
    /// Every request of Brev that got an id, in order: the import's name
    /// and the bytes; the request's id is its place here plus one
    /// (SPEC-J.2.2 to SPEC-J.2.4), for appendix J and K together, as the
    /// client numbers them (SPEC-K.2.14). The mock seals and opens
    /// nothing: a test delivers `MSG_DONE` itself.
    pub msg_requests: Vec<(&'static str, Vec<u8>)>,
    /// What a Brev import answers a call that would get an id, when not
    /// 0: `E_GESTURE` or `E_RATE`.
    pub msg_refusal: i32,
    /// Every call of sealed text (ABI 1.8, SPEC appendix K) that the mock
    /// answered, in order: the import, its numbers and the bytes it read.
    /// A request that gets an id (`msg_hold`, `msg_measure`, `msg_talk`,
    /// `msg_forward`) is in `msg_requests` too, and its id is its place
    /// there plus one; the mock keeps no text, and a test delivers the
    /// answers itself.
    pub sealed_calls: Vec<(&'static str, Vec<f64>, Vec<u8>)>,
    /// What a sealed import answers, when not 0: `E_DENIED` for a page
    /// that is not sealed, `E_QUOTA`, `E_RATE` and so on.
    pub sealed_refusal: i32,
    /// The living sounds: id to `(bytes, rate)` (SPEC-F.2.2).
    pub sounds: BTreeMap<i32, (usize, i32)>,
    /// The living sounds that are files of the package (SPEC-M.2.1):
    /// their samples and channels.
    pub opened: BTreeMap<i32, (u32, u8)>,
    /// Every list `snd_scene` answered with 0, in order (SPEC-M.3.1): the
    /// bytes, which `vy_abi::scene::Scene` reads. It answers
    /// `play_refusal` too.
    pub sound_lists: Vec<Vec<u8>>,
    /// Lists answered with 0 since the last `dl_begin` (SPEC-M.3.2).
    pub lists_in_frame: i32,
    /// The last sound id given.
    pub last_sound: i32,
    /// `(sound, left, right, pitch)` of every `snd_play` answered with 0,
    /// in order (SPEC-F.2.4).
    pub plays: Vec<(i32, i32, i32, i32)>,
    /// What `snd_play` answers once its arguments hold: 0, or
    /// `E_GESTURE` for a page nobody has pressed in (SPEC-F.2.5).
    pub play_refusal: i32,
    /// Plays answered with 0 since the last `dl_begin`: the mock counts
    /// a frame from there (SPEC-F.2.4).
    pub plays_in_frame: i32,
    /// `(id, x, y, w, h, url)` from `link_register` since the last `dl_begin`.
    pub links: Vec<(i32, f32, f32, f32, f32, String)>,
    /// `(url, replace)` from `navigate`.
    pub navigations: Vec<(String, bool)>,
    /// Value `now_ms` returns.
    pub now_ms: i64,
    /// State of the random source (xorshift64*).
    pub rng: u64,
    /// Storage behind `state_*` when `caps.storage`.
    pub state: BTreeMap<Vec<u8>, Vec<u8>>,
    /// How many bytes that may hold in all, keys and values, before
    /// `state_put` answers `E_QUOTA`; `None` for no end.
    pub state_quota: Option<usize>,
    /// Clipboard behind `clipboard_*` when `caps.clipboard`.
    pub clipboard: String,
    /// The requests the page has open when `caps.net`, oldest first. The
    /// mock makes no request: a test reads what the page asked, gives the
    /// answer with [`MockHost::answer_fetch`] and delivers
    /// `Event::FetchDone` to the page itself. No origin is checked.
    pub fetches: Vec<Fetch>,
    /// The id the last request was given.
    pub last_fetch: i32,
    /// Granted capabilities.
    pub caps: Caps,
    /// True while the page handles the `KEY_DOWN` for Ctrl+C or Ctrl+X the
    /// host delivered: `clipboard_write` then succeeds without capability
    /// `clipboard` (SPEC-8.2.4). Set it with [`as_copy_gesture`].
    pub copy_gesture: bool,
    /// The size in pixels of the package's images by resource id, for
    /// `dl_sprite`: a source rectangle that reaches outside a size given
    /// here is `E_ARG`, as in the host (SPEC-D.2.2). An id with no size
    /// here is taken to be as large as an image can be, 8192 × 8192, so
    /// a test that wants its rectangles checked says how large the
    /// sheet is.
    pub image_sizes: BTreeMap<i32, (u32, u32)>,
    /// The package's files of raw data by resource id, for `res_read`
    /// (SPEC-L.32.1).
    pub files: BTreeMap<i32, Vec<u8>>,
    /// The resources still on their way (SPEC-M.4.1): `res_ready` says 0
    /// of them, and what is in `files` cannot be read before it is taken
    /// from here. The mock knows no other of the package's images, and says
    /// 1 of any id.
    pub coming: BTreeSet<i32>,
    /// Bytes of text handed to `text_measure`, `text_caret` and `dl_text`
    /// so far. The host charges a frame for every byte it shapes
    /// (SPEC-5.3.3), so a test can bound what a layout costs: the mock
    /// counts no fuel, but text measured over and over shows here.
    pub text_bytes: u64,
    /// Living 3D models by id, with their `len`, triangles and vertices
    /// (SPEC-D.4.3, SPEC-D.4.4, SPEC-D.5.1).
    pub models: BTreeMap<i32, (u64, u64, u64)>,
    /// The id the last model was given; the next gets one more, and
    /// after 2^31 − 1 there is none (SPEC-D.5.1).
    pub last_model: i32,
    /// The living models that have a skin, with their joints
    /// (SPEC-L.2.1).
    pub skins: BTreeMap<i32, u32>,
    dl_open: bool,
    op_count: u32,
    clip_depth: u32,
}

std::thread_local! {
    static HOST: RefCell<MockHost> = RefCell::new(MockHost::new());
}

/// Run `f` against the current thread's mock host.
pub fn with<R>(f: impl FnOnce(&mut MockHost) -> R) -> R {
    HOST.with(|h| f(&mut h.borrow_mut()))
}

/// Replace the current thread's mock host with a fresh one.
pub fn reset() {
    with(|h| *h = MockHost::new());
}

/// Take the current thread's mock host, leaving a fresh one.
pub fn take() -> MockHost {
    with(core::mem::take)
}

/// Run `f` as the host runs the page's handling of a Ctrl+C or Ctrl+X
/// `KEY_DOWN`: a `clipboard_write` inside it succeeds without capability
/// `clipboard` (SPEC-8.2.4), as `vy-runtime` grants it during the copy
/// gesture; `clipboard_read` still needs the capability.
pub fn as_copy_gesture<R>(f: impl FnOnce() -> R) -> R {
    with(|h| h.copy_gesture = true);
    let r = f();
    with(|h| h.copy_gesture = false);
    r
}

/// Run one `vy_frame` of `app` against the mock as the export glue would:
/// open the list, let the page draw, close it. Returns the opcode count the
/// glue would report (SPEC-5.1.2), or the page's error, or `DlClip` for a
/// clip left open (SPEC-6.1.4). The only way to get a [`Frame`] outside the
/// glue, and only natively.
pub fn run_frame<A: App>(app: &mut A, dt_ms: i32) -> Result<u32, VyError> {
    let mut f = Frame::begin();
    let drawn = app.frame(&mut f, dt_ms);
    let ended = f.end();
    drawn.and(ended)
}

/// The ops of a list's 3D part a `GLASS`, `SPARKS` or `TRAIL` may follow
/// (SPEC-H.2.1, SPEC-L.4.3): every one of them.
const ANY_OF_THE_LAYER: [u8; 24] = [
    vy_abi::op::SCENE,
    vy_abi::op::MESH,
    vy_abi::op::LOOK,
    vy_abi::op::LIGHT,
    vy_abi::op::SHADE,
    vy_abi::op::GRADE,
    vy_abi::op::RELIEF,
    vy_abi::op::TOON,
    vy_abi::op::FOCUS,
    vy_abi::op::RIM,
    vy_abi::op::AIR,
    vy_abi::op::WATER,
    vy_abi::op::MANY,
    vy_abi::op::MATTER,
    vy_abi::op::CUT,
    vy_abi::op::MIRROR,
    vy_abi::op::FAR,
    vy_abi::op::SHEER,
    vy_abi::op::WIND,
    vy_abi::op::CLOUDS,
    vy_abi::op::BEND,
    vy_abi::op::GLASS,
    vy_abi::op::SPARKS,
    vy_abi::op::TRAIL,
];

impl MockHost {
    /// A host with nothing recorded and no capabilities.
    pub fn new() -> Self {
        Self {
            rng: 0x5EED_5EED_0000_0001,
            ..Self::default()
        }
    }

    /// Accepted display-list ops between the last `Begin` and `End`,
    /// excluding both markers.
    pub fn frame_ops(&self) -> &[Op] {
        let start = self
            .ops
            .iter()
            .rposition(|o| *o == Op::Begin)
            .map_or(0, |i| i + 1);
        let end = self.ops[start..]
            .iter()
            .position(|o| *o == Op::End)
            .map_or(self.ops.len(), |i| start + i);
        &self.ops[start..end]
    }

    /// True between `dl_begin` and `dl_end`.
    pub fn dl_open(&self) -> bool {
        self.dl_open
    }

    fn refuse(&mut self, name: &str, code: i32) {
        // Every code by the name the SDK gives it.
        let n = crate::error::VyError::from_code(code).map_or("OK", crate::error::VyError::name);
        self.refusals.push(alloc::format!("{name}: {n}"));
    }

    fn gate(&mut self, name: &str) -> Result<(), i32> {
        if !self.dl_open {
            self.refuse(name, err::E_DL_STATE);
            return Err(err::E_DL_STATE);
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse(name, err::E_DL_FULL);
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    fn style(&self, id: i32) -> Option<Style> {
        usize::try_from(id)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| self.styles.get(i))
            .copied()
    }

    /// Lines of `text` wrapped at `max_w` under the mock model.
    fn lines(size_px: f32, max_w: f32, text: &str) -> Vec<f32> {
        let cw = size_px * CHAR_WIDTH_FACTOR;
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut line_w = 0.0f32;
            let mut any = false;
            for word in para.split(' ') {
                let w = word.chars().count() as f32 * cw;
                let with_space = if any { line_w + cw + w } else { w };
                if any && max_w > 0.0 && with_space > max_w {
                    lines.push(line_w);
                    line_w = w;
                } else {
                    line_w = with_space;
                }
                any = true;
            }
            lines.push(line_w);
        }
        lines
    }

    fn measure(&self, style: Style, max_w: f32, text: &str) -> (f32, f32) {
        let lines = Self::lines(style.size_px, max_w, text);
        let w = lines.iter().copied().fold(0.0f32, f32::max);
        (w, lines.len() as f32 * style.size_px * LINE_HEIGHT_FACTOR)
    }

    fn text_arg(bytes: &[u8], cap: u32) -> Result<&str, i32> {
        if bytes.len() > cap as usize {
            return Err(err::E_ARG);
        }
        core::str::from_utf8(bytes).map_err(|_| err::E_ARG)
    }

    pub(crate) fn abi_version(&self) -> i32 {
        ABI_VERSION
    }

    pub(crate) fn log(&mut self, lvl: i32, bytes: &[u8]) -> i32 {
        if bytes.len() > limits::MAX_LOG_BYTES as usize {
            self.refuse("log", err::E_ARG);
            return err::E_ARG;
        }
        // Any level outside 0..=3 is recorded as 3, like the host (SPEC-5.2.1).
        self.logs.push((
            level::clamp(lvl),
            String::from_utf8_lossy(bytes).into_owned(),
        ));
        err::OK
    }

    /// `res_ready` (SPEC-M.4.1).
    pub(crate) fn res_ready(&mut self, id: i32) -> i32 {
        if !(1..=i32::from(u16::MAX)).contains(&id) {
            self.refuse("res_ready", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        i32::from(!self.coming.contains(&id))
    }

    /// `res_read` (SPEC-L.32.2): the bytes it would copy, or all that are
    /// left with `max` 0.
    pub(crate) fn res_read(&mut self, id: i32, at: i32, max: i32) -> Result<Vec<u8>, i32> {
        let here = !self.coming.contains(&id);
        let Some(file) = self.files.get(&id).filter(|_| here) else {
            self.refuse("res_read", err::E_RESOURCE);
            return Err(err::E_RESOURCE);
        };
        let rest = usize::try_from(at).ok().and_then(|at| file.get(at..));
        let Some(rest) = rest.filter(|_| max >= 0) else {
            self.refuse("res_read", err::E_ARG);
            return Err(err::E_ARG);
        };
        let n = if max == 0 {
            rest.len()
        } else {
            rest.len().min(max as usize)
        };
        Ok(rest[..n].to_vec())
    }

    pub(crate) fn request_frame(&mut self) {
        self.frame_requests += 1;
    }

    pub(crate) fn exit(&mut self, code: i32) {
        self.exit_code = Some(code);
    }

    pub(crate) fn dl_begin(&mut self) -> i32 {
        if self.dl_open {
            self.refuse("dl_begin", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        self.dl_open = true;
        self.op_count = 0;
        self.plays_in_frame = 0;
        self.lists_in_frame = 0;
        self.clip_depth = 0;
        // Links live per frame (SPEC-5.2.10), and the runtime starts a new
        // semantic tree for every `vy_frame`, which a page enters through
        // `Frame::begin` (SPEC-10.1.1).
        self.links.clear();
        self.new_frame();
        self.ops.push(Op::Begin);
        err::OK
    }

    pub(crate) fn dl_end(&mut self) -> i32 {
        if !self.dl_open {
            self.refuse("dl_end", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        self.dl_open = false;
        self.ops.push(Op::End);
        if self.clip_depth != 0 {
            self.refuse("dl_end", err::E_DL_CLIP);
            return err::E_DL_CLIP;
        }
        err::OK
    }

    pub(crate) fn dl_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: i32,
    ) -> i32 {
        if let Err(c) = self.gate("dl_rect") {
            return c;
        }
        self.op_count += 1;
        self.ops.push(Op::Rect {
            x,
            y,
            w,
            h,
            radius,
            color: color as u32,
        });
        err::OK
    }

    pub(crate) fn dl_text(&mut self, x: f32, y: f32, w: f32, style_id: i32, bytes: &[u8]) -> i64 {
        if let Err(c) = self.gate("dl_text") {
            return i64::from(c);
        }
        let Some(style) = self.style(style_id) else {
            self.refuse("dl_text", err::E_STYLE);
            return i64::from(err::E_STYLE);
        };
        let text = match Self::text_arg(bytes, limits::MAX_TEXT_BYTES) {
            Ok(t) => t,
            Err(c) => {
                self.refuse("dl_text", c);
                return i64::from(c);
            }
        };
        self.text_bytes += text.len() as u64;
        let (tw, th) = self.measure(style, w, text);
        self.op_count += 1;
        self.ops.push(Op::Text {
            x,
            y,
            max_w: w,
            style_id,
            text: text.into(),
        });
        pack(tw, th)
    }

    pub(crate) fn dl_image(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: i32,
        f: i32,
    ) -> i32 {
        if let Err(c) = self.gate("dl_image") {
            return c;
        }
        if !(fit::COVER..=fit::MAX).contains(&f) {
            self.refuse("dl_image", err::E_ARG);
            return err::E_ARG;
        }
        if resource_id <= 0 || resource_id > i32::from(u16::MAX) {
            self.refuse("dl_image", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        self.op_count += 1;
        self.ops.push(Op::Image {
            x,
            y,
            w,
            h,
            resource_id,
            fit: f,
        });
        err::OK
    }

    /// `dl_sprite`, refusing in the order of SPEC-D.2.2.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dl_sprite(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: i32,
        src: [i32; 4],
        flags: i32,
    ) -> i32 {
        if let Err(c) = self.gate("dl_sprite") {
            return c;
        }
        if resource_id <= 0 || resource_id > i32::from(u16::MAX) {
            self.refuse("dl_sprite", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        if !self.within(resource_id, src) || flags & !sprite::KNOWN != 0 {
            self.refuse("dl_sprite", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Sprite {
            x,
            y,
            w,
            h,
            resource_id,
            src,
            flags,
        });
        err::OK
    }

    /// `dl_picture`, refusing in the order of SPEC-L.34.2.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dl_picture(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: i32,
        src: [i32; 4],
        tint: i32,
    ) -> i32 {
        if let Err(c) = self.gate("dl_picture") {
            return c;
        }
        if resource_id <= 0 || resource_id > i32::from(u16::MAX) {
            self.refuse("dl_picture", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        if !self.within(resource_id, src) {
            self.refuse("dl_picture", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Picture {
            x,
            y,
            w,
            h,
            resource_id,
            src,
            tint: tint as u32,
        });
        err::OK
    }

    /// The rectangle lies within the image, as far as the test has said
    /// how large that is.
    fn within(&self, resource_id: i32, src: [i32; 4]) -> bool {
        let side = i64::from(limits::MAX_IMAGE_SIDE_PX);
        let (iw, ih) = self
            .image_sizes
            .get(&resource_id)
            .map_or((side, side), |&(w, h)| (i64::from(w), i64::from(h)));
        let [sx, sy, sw, sh] = src.map(i64::from);
        sx >= 0 && sy >= 0 && sw >= 1 && sh >= 1 && sx + sw <= iw && sy + sh <= ih
    }

    /// The ops of the open list since its `dl_begin`.
    fn list(&self) -> &[Op] {
        let start = self
            .ops
            .iter()
            .rposition(|o| matches!(o, Op::Begin))
            .map_or(0, |i| i + 1);
        &self.ops[start..]
    }

    /// `m3_model`, refusing in the order of SPEC-D.5.1.
    pub(crate) fn m3_model(&mut self, b: &[u8], len: i32) -> i32 {
        let max = m3::MAX_MODEL_BYTES as i64;
        if i64::from(len) < i64::from(m3::MODEL_HEADER_BYTES)
            || i64::from(len) > max
            || b.len() != len as usize
        {
            self.refuse("m3_model", err::E_ARG);
            return err::E_ARG;
        }
        let word =
            |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
        let (n, k) = (word(0), word(4));
        let shaped = (1..=m3::MAX_VERTICES as usize).contains(&n)
            && k.is_multiple_of(3)
            && (3..=m3::MAX_INDICES as usize).contains(&k)
            && b.len() == 8 + 36 * n + 2 * k;
        let values = shaped
            && (0..n).all(|i| {
                let at = 8 + 36 * i;
                (0..8).all(|j| {
                    let v = f32::from_le_bytes([
                        b[at + 4 * j],
                        b[at + 4 * j + 1],
                        b[at + 4 * j + 2],
                        b[at + 4 * j + 3],
                    ]);
                    v.is_finite() && v.abs() <= m3::MAX_MAGNITUDE
                }) && b[at + 35] == 0
            })
            && (0..k).all(|i| {
                let at = 8 + 36 * n + 2 * i;
                usize::from(u16::from_le_bytes([b[at], b[at + 1]])) < n
            });
        if !values {
            self.refuse("m3_model", err::E_ARG);
            return err::E_ARG;
        }
        let bytes: u64 = self.models.values().map(|m| m.0).sum();
        if self.models.len() as u32 >= m3::MAX_MODELS
            || bytes + b.len() as u64 > m3::MAX_MODELS_BYTES
            || self.last_model == i32::MAX
        {
            self.refuse("m3_model", err::E_QUOTA);
            return err::E_QUOTA;
        }
        self.last_model += 1;
        self.models
            .insert(self.last_model, (b.len() as u64, (k / 3) as u64, n as u64));
        self.last_model
    }

    /// `m3_drop` (SPEC-D.5.2).
    pub(crate) fn m3_drop(&mut self, model: i32) -> i32 {
        self.skins.remove(&model);
        if self.models.remove(&model).is_some() {
            err::OK
        } else {
            self.refuse("m3_drop", err::E_ARG);
            err::E_ARG
        }
    }

    /// `dl_scene`, refusing in the order of SPEC-D.5.3.
    pub(crate) fn dl_scene(&mut self, b: &[u8]) -> i32 {
        if !self.dl_open || self.op_count != 0 {
            self.refuse("dl_scene", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_scene", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::SCENE_ARG_BYTES as usize {
            self.refuse("dl_scene", err::E_ARG);
            return err::E_ARG;
        }
        let v: [f32; 43] = core::array::from_fn(|i| {
            f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        });
        let colour = |at: usize, most: f32| (0..3).all(|j| (0.0..=most).contains(&v[at + j]));
        let valid = v
            .iter()
            .all(|x| x.is_finite() && x.abs() <= m3::MAX_MAGNITUDE)
            && v[12] > 0.0
            && m3::MIN_NEAR <= v[15]
            && v[15] < v[16]
            && (17..20).any(|i| v[i] != 0.0)
            && [20, 23, 26, 29]
                .iter()
                .all(|&at| colour(at, m3::MAX_COLOUR))
            && colour(40, 1.0)
            && 0.0 <= v[32]
            && v[32] < v[33]
            && (0.0..=1.0).contains(&v[34])
            && v[38] >= m3::MIN_SHADOW_SIZE
            && v[39] >= m3::MIN_SHADOW_SIZE;
        if !valid {
            self.refuse("dl_scene", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Scene(v));
        err::OK
    }

    /// `dl_mesh`, refusing in the order of SPEC-D.5.4.
    pub(crate) fn dl_mesh(&mut self, model: i32, b: &[u8]) -> i32 {
        let layer = self.list();
        let in_layer = matches!(layer.first(), Some(Op::Scene(_)))
            && layer[1..].iter().all(|o| matches!(o, Op::Mesh { .. }));
        if !self.dl_open || !in_layer {
            self.refuse("dl_mesh", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let meshes = layer.len() as u32 - 1;
        let (mut tris, mut verts) = (0u64, 0u64);
        for o in &layer[1..] {
            if let Op::Mesh { model, .. } = o {
                if let Some(m) = self.models.get(model) {
                    tris += m.1;
                    verts += m.2;
                }
            }
        }
        let this = self.models.get(&model).copied().unwrap_or((0, 0, 0));
        if self.op_count >= limits::MAX_OPS_PER_FRAME
            || meshes >= m3::MAX_MESHES
            || tris + this.1 > m3::MAX_TRIANGLES
            || verts + this.2 > m3::MAX_LIST_VERTICES
        {
            self.refuse("dl_mesh", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::MESH_ARG_BYTES as usize || !self.models.contains_key(&model) {
            self.refuse("dl_mesh", err::E_ARG);
            return err::E_ARG;
        }
        let f = |i: usize| f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let word =
            |i: usize| i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let (image, flags) = (word(12), word(17));
        if image != 0 {
            if image < 0 || image > i32::from(u16::MAX) {
                self.refuse("dl_mesh", err::E_RESOURCE);
                return err::E_RESOURCE;
            }
            if let Some(&(w, h)) = self.image_sizes.get(&image) {
                if w != h || !w.is_power_of_two() || w > m3::MAX_IMAGE_SIDE {
                    self.refuse("dl_mesh", err::E_ARG);
                    return err::E_ARG;
                }
            }
        }
        let valid = (0..12).all(|i| f(i).is_finite() && f(i).abs() <= m3::MAX_MAGNITUDE)
            && (13..16).all(|i| (0.0..=m3::MAX_COLOUR).contains(&f(i)))
            && (0.0..=1.0).contains(&f(16))
            && (0..=m3::KNOWN).contains(&flags);
        if !valid {
            self.refuse("dl_mesh", err::E_ARG);
            return err::E_ARG;
        }
        let mut args = [0u8; 72];
        args.copy_from_slice(b);
        self.op_count += 1;
        self.ops.push(Op::Mesh { model, args });
        err::OK
    }

    /// Where the list's 3D part stands (SPEC-D.4.2, SPEC-H.2.1): every op
    /// of the list is of it, and the last is one of `after`.
    fn layer_after(&self, after: &[u8]) -> bool {
        let layer = self.list();
        let code = |o: &Op| match o {
            Op::Scene(_) => Some(vy_abi::op::SCENE),
            Op::Mesh { .. } => Some(vy_abi::op::MESH),
            Op::Look(_) => Some(vy_abi::op::LOOK),
            Op::Light(_) => Some(vy_abi::op::LIGHT),
            Op::Glass { .. } => Some(vy_abi::op::GLASS),
            Op::Shade(_) => Some(vy_abi::op::SHADE),
            Op::Grade(_) => Some(vy_abi::op::GRADE),
            Op::Relief { .. } => Some(vy_abi::op::RELIEF),
            Op::Toon(..) => Some(vy_abi::op::TOON),
            Op::Focus(..) => Some(vy_abi::op::FOCUS),
            Op::Rim { .. } => Some(vy_abi::op::RIM),
            Op::Air(_) => Some(vy_abi::op::AIR),
            Op::Water { .. } => Some(vy_abi::op::WATER),
            Op::Many { .. } => Some(vy_abi::op::MANY),
            Op::Matter { .. } => Some(vy_abi::op::MATTER),
            Op::Cut { .. } => Some(vy_abi::op::CUT),
            Op::Mirror { .. } => Some(vy_abi::op::MIRROR),
            Op::Far { .. } => Some(vy_abi::op::FAR),
            Op::Sheer { .. } => Some(vy_abi::op::SHEER),
            Op::Wind { .. } => Some(vy_abi::op::WIND),
            Op::Clouds { .. } => Some(vy_abi::op::CLOUDS),
            Op::Bend { .. } => Some(vy_abi::op::BEND),
            Op::Sparks { .. } => Some(vy_abi::op::SPARKS),
            Op::Trail { .. } => Some(vy_abi::op::TRAIL),
            _ => None,
        };
        matches!(layer.first(), Some(Op::Scene(_)))
            && layer.iter().all(|o| code(o).is_some())
            && layer
                .last()
                .and_then(code)
                .is_some_and(|c| after.contains(&c))
    }

    /// `dl_look`, refusing in the order of SPEC-H.2.2.
    pub(crate) fn dl_look(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        if !self.dl_open || !self.layer_after(&[op::SCENE, op::MESH]) {
            self.refuse("dl_look", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_look", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        let v: [f32; 4] = core::array::from_fn(|i| {
            f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        });
        let valid = (m3::EXPOSURE.0..=m3::EXPOSURE.1).contains(&v[0])
            && (0.0..=1.0).contains(&v[1])
            && (0.0..=m3::MAX_BLOOM_FROM).contains(&v[2])
            && (0.0..=m3::MAX_HAZE).contains(&v[3]);
        if b.len() != m3::LOOK_ARG_BYTES as usize || !valid {
            self.refuse("dl_look", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Look(v));
        err::OK
    }

    /// `dl_light`, refusing in the order of SPEC-H.2.3.
    pub(crate) fn dl_light(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        if !self.dl_open || !self.layer_after(&[op::SCENE, op::MESH, op::LOOK, op::LIGHT]) {
            self.refuse("dl_light", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let lights = self
            .list()
            .iter()
            .filter(|o| matches!(o, Op::Light(_)))
            .count() as u32;
        if self.op_count >= limits::MAX_OPS_PER_FRAME || lights >= m3::MAX_LIGHTS {
            self.refuse("dl_light", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        let v: [f32; 7] = core::array::from_fn(|i| {
            f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        });
        let valid = v
            .iter()
            .all(|x| x.is_finite() && x.abs() <= m3::MAX_MAGNITUDE)
            && (3..6).all(|i| (0.0..=m3::MAX_LIGHT_COLOUR).contains(&v[i]))
            && v[6] >= m3::MIN_REACH;
        if b.len() != m3::LIGHT_ARG_BYTES as usize || !valid {
            self.refuse("dl_light", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Light(v));
        err::OK
    }

    /// `dl_glass`, refusing in the order of SPEC-H.2.4, which is
    /// `dl_mesh`'s.
    pub(crate) fn dl_glass(&mut self, model: i32, b: &[u8]) -> i32 {
        if !self.dl_open || !self.layer_after(&ANY_OF_THE_LAYER) {
            self.refuse("dl_glass", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let (drawn, tris, verts, _) = self.layer_counts();
        let this = self.models.get(&model).copied().unwrap_or((0, 0, 0));
        if self.op_count >= limits::MAX_OPS_PER_FRAME
            || drawn >= m3::MAX_MESHES
            || tris + this.1 > m3::MAX_TRIANGLES
            || verts + this.2 > m3::MAX_LIST_VERTICES
        {
            self.refuse("dl_glass", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::GLASS_ARG_BYTES as usize || !self.models.contains_key(&model) {
            self.refuse("dl_glass", err::E_ARG);
            return err::E_ARG;
        }
        let f = |i: usize| f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let word =
            |i: usize| i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let (image, flags) = (word(12), word(18));
        if image != 0 {
            if image < 0 || image > i32::from(u16::MAX) {
                self.refuse("dl_glass", err::E_RESOURCE);
                return err::E_RESOURCE;
            }
            if let Some(&(w, h)) = self.image_sizes.get(&image) {
                if w != h || !w.is_power_of_two() || w > m3::MAX_IMAGE_SIDE {
                    self.refuse("dl_glass", err::E_ARG);
                    return err::E_ARG;
                }
            }
        }
        let valid = (0..12).all(|i| f(i).is_finite() && f(i).abs() <= m3::MAX_MAGNITUDE)
            && (13..16).all(|i| (0.0..=m3::MAX_LIGHT_COLOUR).contains(&f(i)))
            && (0.0..=1.0).contains(&f(16))
            && (0.0..=1.0).contains(&f(17))
            && (0..=m3::GLASS_KNOWN).contains(&flags);
        if !valid {
            self.refuse("dl_glass", err::E_ARG);
            return err::E_ARG;
        }
        let mut args = [0u8; 76];
        args.copy_from_slice(b);
        self.op_count += 1;
        self.ops.push(Op::Glass { model, args });
        err::OK
    }

    /// `m3_skin`, refusing in the order of SPEC-L.2.1: the length, the
    /// model and its skin, then the quota.
    pub(crate) fn m3_skin(&mut self, b: &[u8], len: i32) -> i32 {
        let head = m3::SKIN_HEADER_BYTES as i64;
        if i64::from(len) < head
            || i64::from(len) > m3::MAX_SKIN_BYTES as i64
            || b.len() != len as usize
        {
            self.refuse("m3_skin", err::E_ARG);
            return err::E_ARG;
        }
        let word =
            |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
        let (n, k, j) = (word(0), word(4), word(8));
        let shaped = (1..=m3::MAX_VERTICES as usize).contains(&n)
            && k.is_multiple_of(3)
            && (3..=m3::MAX_INDICES as usize).contains(&k)
            && b.len() == 12 + 44 * n + 2 * k
            && (1..=m3::MAX_JOINTS as usize).contains(&j);
        let values = shaped
            && (0..n).all(|i| {
                let at = 12 + 44 * i;
                let finite = (0..8).all(|x| {
                    let v = f32::from_le_bytes([
                        b[at + 4 * x],
                        b[at + 4 * x + 1],
                        b[at + 4 * x + 2],
                        b[at + 4 * x + 3],
                    ]);
                    v.is_finite() && v.abs() <= m3::MAX_MAGNITUDE
                });
                let sum: u32 = b[at + 40..at + 44].iter().map(|&w| u32::from(w)).sum();
                finite
                    && b[at + 35] == 0
                    && b[at + 36..at + 40].iter().all(|&a| usize::from(a) < j)
                    && sum == m3::WEIGHT_SUM
            })
            && (0..k).all(|i| {
                let at = 12 + 44 * n + 2 * i;
                usize::from(u16::from_le_bytes([b[at], b[at + 1]])) < n
            });
        if !values {
            self.refuse("m3_skin", err::E_ARG);
            return err::E_ARG;
        }
        let bytes: u64 = self.models.values().map(|m| m.0).sum();
        if self.models.len() as u32 >= m3::MAX_MODELS
            || bytes + b.len() as u64 > m3::MAX_MODELS_BYTES
            || self.last_model == i32::MAX
        {
            self.refuse("m3_skin", err::E_QUOTA);
            return err::E_QUOTA;
        }
        self.last_model += 1;
        self.models
            .insert(self.last_model, (b.len() as u64, (k / 3) as u64, n as u64));
        self.skins.insert(self.last_model, j as u32);
        self.last_model
    }

    /// `dl_bend`, refusing in the order of SPEC-L.2.2.
    pub(crate) fn dl_bend(&mut self, model: i32, b: &[u8], joints: i32) -> i32 {
        use vy_abi::op;
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::BEND,
            op::MANY,
        ];
        if !self.dl_open || !self.layer_after(&after) {
            self.refuse("dl_bend", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if !(1..=m3::MAX_JOINTS as i32).contains(&joints) {
            self.refuse("dl_bend", err::E_ARG);
            return err::E_ARG;
        }
        let (mut drawn, mut tris, mut verts, mut bends, mut held) = (0u32, 0u64, 0u64, 0u32, 0u32);
        for o in self.list() {
            if let Op::Mesh { model, .. } | Op::Glass { model, .. } | Op::Bend { model, .. } = o {
                drawn += 1;
                if let Some(m) = self.models.get(model) {
                    tris += m.1;
                    verts += m.2;
                }
            }
            if let Op::Bend { args, .. } = o {
                bends += 1;
                held += ((args.len() - 72) / 48) as u32;
            }
        }
        let this = self.models.get(&model).copied().unwrap_or((0, 0, 0));
        if self.op_count >= limits::MAX_OPS_PER_FRAME
            || drawn >= m3::MAX_MESHES
            || tris + this.1 > m3::MAX_TRIANGLES
            || verts + this.2 > m3::MAX_LIST_VERTICES
            || bends >= m3::MAX_BENDS
            || held + joints as u32 > m3::MAX_LIST_JOINTS
        {
            self.refuse("dl_bend", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::bend_arg_bytes(joints as u32) as usize
            || self.skins.get(&model) != Some(&(joints as u32))
        {
            self.refuse("dl_bend", err::E_ARG);
            return err::E_ARG;
        }
        let f = |i: usize| f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let word =
            |i: usize| i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let (image, flags) = (word(12), word(17));
        if image != 0 {
            if image < 0 || image > i32::from(u16::MAX) {
                self.refuse("dl_bend", err::E_RESOURCE);
                return err::E_RESOURCE;
            }
            if let Some(&(w, h)) = self.image_sizes.get(&image) {
                if w != h || !w.is_power_of_two() || w > m3::MAX_IMAGE_SIDE {
                    self.refuse("dl_bend", err::E_ARG);
                    return err::E_ARG;
                }
            }
        }
        let finite = |i: usize| f(i).is_finite() && f(i).abs() <= m3::MAX_MAGNITUDE;
        let valid = (0..12).all(finite)
            && (13..16).all(|i| (0.0..=m3::MAX_COLOUR).contains(&f(i)))
            && (0.0..=1.0).contains(&f(16))
            && (0..=m3::KNOWN).contains(&flags)
            && (18..b.len() / 4).all(finite);
        if !valid {
            self.refuse("dl_bend", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Bend {
            model,
            args: b.to_vec(),
        });
        err::OK
    }

    /// The list's `MESH`, `GLASS`, `BEND`, `SPARKS` and `TRAIL`, the
    /// triangles and vertices SPEC-D.4.3 counts for them, and the sparks of
    /// its `SPARKS` (SPEC-L.4.3).
    fn layer_counts(&self) -> (u32, u64, u64, u32) {
        let (mut drawn, mut tris, mut verts, mut sparks) = (0u32, 0u64, 0u64, 0u32);
        for o in self.list() {
            match o {
                Op::Mesh { model, .. }
                | Op::Glass { model, .. }
                | Op::Bend { model, .. }
                | Op::Water { model, .. } => {
                    drawn += 1;
                    if let Some(m) = self.models.get(model) {
                        tris += m.1;
                        verts += m.2;
                    }
                }
                Op::Sparks { args } => {
                    let n = ((args.len() - 24) / 24) as u64;
                    drawn += 1;
                    tris += 2 * n;
                    verts += 4 * n;
                    sparks += n as u32;
                }
                Op::Trail { args } => {
                    let n = ((args.len() - 20) / 20) as u64;
                    drawn += 1;
                    tris += 2 * (n - 1);
                    verts += 2 * n;
                }
                _ => {}
            }
        }
        (drawn, tris, verts, sparks)
    }

    /// `dl_sparks` (`trail` false) or `dl_trail` (true), refusing in the
    /// order of SPEC-L.4.1 and SPEC-L.4.2.
    fn dl_made(&mut self, b: &[u8], count: i32, trail: bool) -> i32 {
        let name = if trail { "dl_trail" } else { "dl_sparks" };
        if !self.dl_open || !self.layer_after(&ANY_OF_THE_LAYER) {
            self.refuse(name, err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let range = if trail {
            m3::TRAIL_POINTS
        } else {
            (1, m3::MAX_SPARKS)
        };
        if !(range.0 as i32..=range.1 as i32).contains(&count) {
            self.refuse(name, err::E_ARG);
            return err::E_ARG;
        }
        let n = count as u64;
        let (drawn, tris, verts, sparks) = self.layer_counts();
        let (t, v) = if trail {
            (2 * (n - 1), 2 * n)
        } else {
            (2 * n, 4 * n)
        };
        if self.op_count >= limits::MAX_OPS_PER_FRAME
            || drawn >= m3::MAX_MESHES
            || tris + t > m3::MAX_TRIANGLES
            || verts + v > m3::MAX_LIST_VERTICES
            || (!trail && sparks as u64 + n > u64::from(m3::MAX_LIST_SPARKS))
        {
            self.refuse(name, err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        let (head, each) = if trail {
            (m3::TRAIL_HEADER_BYTES, m3::TRAIL_POINT_BYTES)
        } else {
            (m3::SPARKS_HEADER_BYTES, m3::SPARK_BYTES)
        };
        if b.len() != (head + each * count as u32) as usize {
            self.refuse(name, err::E_ARG);
            return err::E_ARG;
        }
        let f = |at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let word = |at: usize| i32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let image = word(0);
        if image != 0 {
            if image < 0 || image > i32::from(u16::MAX) {
                self.refuse(name, err::E_RESOURCE);
                return err::E_RESOURCE;
            }
            if let Some(&(w, h)) = self.image_sizes.get(&image) {
                if w != h || !w.is_power_of_two() || w > m3::MAX_IMAGE_SIDE {
                    self.refuse(name, err::E_ARG);
                    return err::E_ARG;
                }
            }
        }
        let finite = |at: usize| f(at).is_finite() && f(at).abs() <= m3::MAX_MAGNITUDE;
        let cells = if trail { 1 } else { word(16) };
        let flags = word(if trail { 16 } else { 20 });
        let valid = (1..4).all(|i| (0.0..=m3::MAX_LIGHT_COLOUR).contains(&f(4 * i)))
            && (1..=m3::MAX_CELLS as i32).contains(&cells)
            && flags & !m3::SPARKS_KNOWN == 0
            && (0..count as usize).all(|i| {
                let at = head as usize + each as usize * i;
                (0..4).all(|k| finite(at + 4 * k))
                    && f(at + 12) >= 0.0
                    && (trail || (i32::from(b[at + 20]) < cells * cells && b[at + 21] == 0))
            });
        if !valid {
            self.refuse(name, err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        let args = b.to_vec();
        self.ops.push(if trail {
            Op::Trail { args }
        } else {
            Op::Sparks { args }
        });
        err::OK
    }

    /// `dl_sparks`, refusing in the order of SPEC-L.4.1.
    pub(crate) fn dl_sparks(&mut self, b: &[u8], count: i32) -> i32 {
        self.dl_made(b, count, false)
    }

    /// `dl_trail`, refusing in the order of SPEC-L.4.2.
    pub(crate) fn dl_trail(&mut self, b: &[u8], count: i32) -> i32 {
        self.dl_made(b, count, true)
    }

    /// The list has a `LOOK` (SPEC-I.2.1).
    fn has_look(&self) -> bool {
        self.list().iter().any(|o| matches!(o, Op::Look(_)))
    }

    /// `dl_shade`, refusing in the order of SPEC-I.2.2.
    pub(crate) fn dl_shade(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        if !self.dl_open || !self.has_look() || !self.layer_after(&[op::LOOK, op::LIGHT]) {
            self.refuse("dl_shade", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_shade", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        let f = |i: usize| f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let word =
            |i: usize| i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let valid = b.len() == m3::SHADE_ARG_BYTES as usize
            && (m3::AO_RADIUS.0..=m3::AO_RADIUS.1).contains(&f(0))
            && (0.0..=1.0).contains(&f(1))
            && (0..=m3::MAX_SOFT).contains(&word(2))
            && (1..=m3::MAX_SHARP).contains(&word(3))
            && (0.0..=m3::MAX_SHAFTS).contains(&f(4));
        if !valid {
            self.refuse("dl_shade", err::E_ARG);
            return err::E_ARG;
        }
        let mut args = [0u8; 20];
        args.copy_from_slice(b);
        self.op_count += 1;
        self.ops.push(Op::Shade(args));
        err::OK
    }

    /// `dl_grade`, refusing in the order of SPEC-I.2.3.
    pub(crate) fn dl_grade(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        if !self.dl_open || !self.has_look() || !self.layer_after(&[op::LOOK, op::LIGHT, op::SHADE])
        {
            self.refuse("dl_grade", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_grade", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::GRADE_ARG_BYTES as usize {
            self.refuse("dl_grade", err::E_ARG);
            return err::E_ARG;
        }
        let v: [f32; 5] = core::array::from_fn(|i| {
            f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        });
        let valid = b.len() == m3::GRADE_ARG_BYTES as usize
            && v.iter()
                .zip(m3::GRADE_RANGES)
                .all(|(x, (least, most))| (least..=most).contains(x));
        if !valid {
            self.refuse("dl_grade", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Grade(v));
        err::OK
    }

    /// `dl_toon`, refusing in the order of SPEC-L.6.2.
    pub(crate) fn dl_toon(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [op::LOOK, op::LIGHT, op::SHADE, op::GRADE, op::RELIEF];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_toon", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_toon", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::TOON_ARG_BYTES as usize {
            self.refuse("dl_toon", err::E_ARG);
            return err::E_ARG;
        }
        let bands = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let v: [f32; 11] = core::array::from_fn(|i| {
            let at = 4 + 4 * i;
            f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
        });
        let r = m3::TOON_RANGES;
        let within = |x: f32, (least, most): (f32, f32)| (least..=most).contains(&x);
        let valid = (0..=m3::MAX_BANDS).contains(&bands)
            && within(v[0], r[0])
            && v[1..4].iter().all(|&c| within(c, r[1]))
            && within(v[4], r[2])
            && within(v[5], r[3])
            && v[6..9].iter().all(|&c| within(c, r[4]))
            && within(v[9], r[5])
            && within(v[10], r[6]);
        if !valid {
            self.refuse("dl_toon", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Toon(bands as u8, v));
        err::OK
    }

    /// `dl_focus`, refusing in the order of SPEC-L.8.2.
    pub(crate) fn dl_focus(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_focus", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_focus", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::FOCUS_ARG_BYTES as usize {
            self.refuse("dl_focus", err::E_ARG);
            return err::E_ARG;
        }
        let v: [f32; 4] = core::array::from_fn(|i| {
            let at = 4 * i;
            f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
        });
        let size = i32::from_le_bytes([b[16], b[17], b[18], b[19]]);
        let r = m3::FOCUS_RANGES;
        let (least, most) = m3::FOCUS_SIZES;
        let valid = (least..=most).contains(&size)
            && v.iter().zip(r).all(|(&x, (lo, hi))| (lo..=hi).contains(&x));
        if !valid {
            self.refuse("dl_focus", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Focus(v, size as u8));
        err::OK
    }

    /// `dl_sheer`, refusing in the order of SPEC-L.26.2.
    pub(crate) fn dl_sheer(&mut self, image: i32, amount: f32) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_sheer", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let held: std::vec::Vec<i32> = self
            .list()
            .iter()
            .filter_map(|o| match o {
                Op::Sheer { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        if self.op_count >= limits::MAX_OPS_PER_FRAME || held.len() as u32 >= m3::MAX_SHEERS {
            self.refuse("dl_sheer", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if image == 0 {
            self.refuse("dl_sheer", err::E_ARG);
            return err::E_ARG;
        }
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_sheer", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        if held.contains(&image) || !(0.0..=m3::MAX_SHEER).contains(&amount) {
            self.refuse("dl_sheer", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Sheer { image, amount });
        err::OK
    }

    /// `dl_clouds`, refusing in the order of SPEC-L.30.2.
    pub(crate) fn dl_clouds(&mut self, image: i32, v: [f32; 4]) -> i32 {
        use vy_abi::op;
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
        ];
        if !self.dl_open || !self.layer_after(&after) {
            self.refuse("dl_clouds", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_clouds", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if image == 0 {
            self.refuse("dl_clouds", err::E_ARG);
            return err::E_ARG;
        }
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_clouds", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let [scale, x, z, strength] = v;
        let (least, most) = m3::CLOUD_SCALE;
        if !(least..=most).contains(&scale)
            || !(0.0..=1.0).contains(&x)
            || !(0.0..=1.0).contains(&z)
            || !(0.0..=1.0).contains(&strength)
        {
            self.refuse("dl_clouds", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Clouds { image, v });
        err::OK
    }

    /// `dl_wind`, refusing in the order of SPEC-L.28.2.
    pub(crate) fn dl_wind(&mut self, image: i32, x: f32, z: f32, phase: f32) -> i32 {
        use vy_abi::op;
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
        ];
        if !self.dl_open || !self.layer_after(&after) {
            self.refuse("dl_wind", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let held: std::vec::Vec<i32> = self
            .list()
            .iter()
            .filter_map(|o| match o {
                Op::Wind { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        if self.op_count >= limits::MAX_OPS_PER_FRAME || held.len() as u32 >= m3::MAX_WINDS {
            self.refuse("dl_wind", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if image == 0 {
            self.refuse("dl_wind", err::E_ARG);
            return err::E_ARG;
        }
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_wind", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let wind = -m3::MAX_WIND..=m3::MAX_WIND;
        if held.contains(&image)
            || !wind.contains(&x)
            || !wind.contains(&z)
            || !(0.0..=m3::MAX_PHASE).contains(&phase)
        {
            self.refuse("dl_wind", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Wind {
            image,
            v: [x, z, phase],
        });
        err::OK
    }

    /// `dl_far`, refusing in the order of SPEC-L.24.2.
    pub(crate) fn dl_far(&mut self, centre: [f32; 3], radius: f32, reach: f32) -> i32 {
        use vy_abi::op;
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
        ];
        if !self.dl_open || !self.layer_after(&after) {
            self.refuse("dl_far", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_far", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        let within = |v: f32| v.is_finite() && v.abs() <= m3::MAX_MAGNITUDE;
        if !centre.iter().all(|&v| within(v))
            || !within(radius)
            || !within(reach)
            || radius < m3::MIN_SHADOW_SIZE
            || reach < m3::MIN_SHADOW_SIZE
        {
            self.refuse("dl_far", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Far {
            centre,
            radius,
            reach,
        });
        err::OK
    }

    /// `dl_mirror`, refusing in the order of SPEC-L.22.2.
    pub(crate) fn dl_mirror(&mut self, height: f32, ripple: f32) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_mirror", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_mirror", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if !height.is_finite()
            || height.abs() > m3::MAX_MIRROR_HEIGHT
            || !(0.0..=m3::MAX_RIPPLE).contains(&ripple)
        {
            self.refuse("dl_mirror", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Mirror { height, ripple });
        err::OK
    }

    /// `dl_cut`, refusing in the order of SPEC-L.20.2.
    pub(crate) fn dl_cut(&mut self, image: i32, edge: f32) -> i32 {
        use vy_abi::op;
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
        ];
        if !self.dl_open || !self.layer_after(&after) {
            self.refuse("dl_cut", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let held: std::vec::Vec<i32> = self
            .list()
            .iter()
            .filter_map(|o| match o {
                Op::Cut { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        if self.op_count >= limits::MAX_OPS_PER_FRAME || held.len() as u32 >= m3::MAX_CUTS {
            self.refuse("dl_cut", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if image == 0 {
            self.refuse("dl_cut", err::E_ARG);
            return err::E_ARG;
        }
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_cut", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let (lo, hi) = m3::CUT_EDGE;
        if held.contains(&image) || !(lo..=hi).contains(&edge) {
            self.refuse("dl_cut", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Cut { image, edge });
        err::OK
    }

    /// `dl_matter`, refusing in the order of SPEC-L.18.2.
    pub(crate) fn dl_matter(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_matter", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let held: std::vec::Vec<i32> = self
            .list()
            .iter()
            .filter_map(|o| match o {
                Op::Matter { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        if self.op_count >= limits::MAX_OPS_PER_FRAME || held.len() as u32 >= m3::MAX_MATTERS {
            self.refuse("dl_matter", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::MATTER_ARG_BYTES as usize {
            self.refuse("dl_matter", err::E_ARG);
            return err::E_ARG;
        }
        let image = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let map = i32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        let glow = f32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        if image == 0 || map == 0 {
            self.refuse("dl_matter", err::E_ARG);
            return err::E_ARG;
        }
        if [image, map]
            .iter()
            .any(|&id| id < 0 || id > i32::from(u16::MAX))
        {
            self.refuse("dl_matter", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let side_ok = self
            .image_sizes
            .get(&map)
            .is_none_or(|&(w, h)| w == h && w.is_power_of_two() && w <= m3::MAX_IMAGE_SIDE);
        if !side_ok || held.contains(&image) || !(0.0..=m3::MAX_GLOW).contains(&glow) {
            self.refuse("dl_matter", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Matter { image, map, glow });
        err::OK
    }

    /// `dl_many`, refusing in the order of SPEC-L.16.2.
    pub(crate) fn dl_many(&mut self, model: i32, b: &[u8], count: i32) -> i32 {
        use vy_abi::op;
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::BEND,
            op::MANY,
        ];
        if !self.dl_open || !self.layer_after(&after) {
            self.refuse("dl_many", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if !(1..=m3::MAX_INSTANCES as i32).contains(&count) {
            self.refuse("dl_many", err::E_ARG);
            return err::E_ARG;
        }
        let held: u32 = self
            .list()
            .iter()
            .map(|o| match o {
                Op::Many { count, .. } => *count as u32,
                _ => 0,
            })
            .sum();
        let (drawn, _, _, _) = self.layer_counts();
        if self.op_count >= limits::MAX_OPS_PER_FRAME
            || drawn >= m3::MAX_MESHES
            || held + count as u32 > m3::MAX_LIST_INSTANCES
        {
            self.refuse("dl_many", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::many_arg_bytes(count as u32) as usize || !self.models.contains_key(&model)
        {
            self.refuse("dl_many", err::E_ARG);
            return err::E_ARG;
        }
        let word =
            |i: usize| i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let f = |i: usize| f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let (image, gloss, flags) = (word(0), f(1), word(2));
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_many", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let instances_ok = (0..count as usize).all(|k| {
            let at = 3 + 15 * k;
            (at..at + 12).all(|i| f(i).is_finite() && f(i).abs() <= m3::MAX_MAGNITUDE)
                && (at + 12..at + 15).all(|i| (0.0..=m3::MAX_COLOUR).contains(&f(i)))
        });
        if !(0.0..=1.0).contains(&gloss) || !(0..=m3::MANY_KNOWN).contains(&flags) || !instances_ok
        {
            self.refuse("dl_many", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Many {
            model,
            count,
            args: b.to_vec(),
        });
        err::OK
    }

    /// `dl_water`, refusing in the order of SPEC-L.14.2.
    pub(crate) fn dl_water(&mut self, model: i32, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::BEND,
            op::MANY,
            op::WATER,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_water", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let (drawn, tris, verts, _) = self.layer_counts();
        let waters = self
            .list()
            .iter()
            .filter(|o| matches!(o, Op::Water { .. }))
            .count() as u32;
        let this = self.models.get(&model).copied().unwrap_or((0, 0, 0));
        if self.op_count >= limits::MAX_OPS_PER_FRAME
            || drawn >= m3::MAX_MESHES
            || waters >= m3::MAX_WATERS
            || tris + this.1 > m3::MAX_TRIANGLES
            || verts + this.2 > m3::MAX_LIST_VERTICES
        {
            self.refuse("dl_water", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::WATER_ARG_BYTES as usize || !self.models.contains_key(&model) {
            self.refuse("dl_water", err::E_ARG);
            return err::E_ARG;
        }
        let values: std::vec::Vec<f32> = b
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let most = m3::MAX_MAGNITUDE;
        let valid = values.iter().all(|v| v.is_finite())
            && values[..12].iter().all(|v| v.abs() <= most)
            && values[12..15]
                .iter()
                .all(|&c| (0.0..=m3::MAX_WATER_COLOUR).contains(&c))
            && values[15].abs() <= most
            && values[16..].chunks_exact(4).all(|w| {
                w.iter()
                    .zip(m3::WAVE_RANGES)
                    .all(|(&v, (lo, hi))| (lo..=hi).contains(&v))
            });
        if !valid {
            self.refuse("dl_water", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Water { model, values });
        err::OK
    }

    /// `dl_air`, refusing in the order of SPEC-L.12.2.
    pub(crate) fn dl_air(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_air", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        if self.op_count >= limits::MAX_OPS_PER_FRAME {
            self.refuse("dl_air", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::AIR_ARG_BYTES as usize {
            self.refuse("dl_air", err::E_ARG);
            return err::E_ARG;
        }
        let v: [f32; 2] = core::array::from_fn(|i| {
            f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        });
        let valid = v
            .iter()
            .zip(m3::AIR_RANGES)
            .all(|(&x, (lo, hi))| (lo..=hi).contains(&x));
        if !valid {
            self.refuse("dl_air", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Air(v));
        err::OK
    }

    /// `dl_rim`, refusing in the order of SPEC-L.10.2.
    pub(crate) fn dl_rim(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
        ];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_rim", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let rims: std::vec::Vec<i32> = self
            .list()
            .iter()
            .filter_map(|o| match o {
                Op::Rim { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        if self.op_count >= limits::MAX_OPS_PER_FRAME || rims.len() as u32 >= m3::MAX_RIMS {
            self.refuse("dl_rim", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::RIM_ARG_BYTES as usize {
            self.refuse("dl_rim", err::E_ARG);
            return err::E_ARG;
        }
        let image = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let strength = f32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        let width = f32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        if image == 0 {
            self.refuse("dl_rim", err::E_ARG);
            return err::E_ARG;
        }
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_rim", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let r = m3::RIM_RANGES;
        if rims.contains(&image)
            || !(r[0].0..=r[0].1).contains(&strength)
            || !(r[1].0..=r[1].1).contains(&width)
        {
            self.refuse("dl_rim", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Rim {
            image,
            strength,
            width,
        });
        err::OK
    }

    /// `dl_relief`, refusing in the order of SPEC-I.2.4.
    pub(crate) fn dl_relief(&mut self, b: &[u8]) -> i32 {
        use vy_abi::op;
        let after = [op::LOOK, op::LIGHT, op::SHADE, op::GRADE, op::RELIEF];
        if !self.dl_open || !self.has_look() || !self.layer_after(&after) {
            self.refuse("dl_relief", err::E_DL_STATE);
            return err::E_DL_STATE;
        }
        let reliefs: std::vec::Vec<i32> = self
            .list()
            .iter()
            .filter_map(|o| match o {
                Op::Relief { image, .. } => Some(*image),
                _ => None,
            })
            .collect();
        if self.op_count >= limits::MAX_OPS_PER_FRAME || reliefs.len() as u32 >= m3::MAX_RELIEFS {
            self.refuse("dl_relief", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        if b.len() != m3::RELIEF_ARG_BYTES as usize {
            self.refuse("dl_relief", err::E_ARG);
            return err::E_ARG;
        }
        let image = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let depth = f32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        if image == 0 {
            self.refuse("dl_relief", err::E_ARG);
            return err::E_ARG;
        }
        if image < 0 || image > i32::from(u16::MAX) {
            self.refuse("dl_relief", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        let side_ok = self
            .image_sizes
            .get(&image)
            .is_none_or(|&(w, h)| w == h && w.is_power_of_two() && w <= m3::MAX_IMAGE_SIDE);
        if !side_ok
            || reliefs.contains(&image)
            || !(m3::RELIEF_DEPTH.0..=m3::RELIEF_DEPTH.1).contains(&depth)
        {
            self.refuse("dl_relief", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Relief { image, depth });
        err::OK
    }

    pub(crate) fn dl_path(&mut self, bytes: &[u8], color: i32, stroke_w: f32) -> i32 {
        if let Err(c) = self.gate("dl_path") {
            return c;
        }
        if bytes.len() > limits::MAX_PATH_BYTES as usize || !bytes.len().is_multiple_of(9) {
            self.refuse("dl_path", err::E_ARG);
            return err::E_ARG;
        }
        self.op_count += 1;
        self.ops.push(Op::Path {
            bytes: bytes.to_vec(),
            color: color as u32,
            stroke_w,
        });
        err::OK
    }

    pub(crate) fn dl_clip_push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> i32 {
        if let Err(c) = self.gate("dl_clip_push") {
            return c;
        }
        if self.clip_depth >= limits::MAX_CLIP_DEPTH {
            self.refuse("dl_clip_push", err::E_DL_CLIP);
            return err::E_DL_CLIP;
        }
        self.clip_depth += 1;
        self.op_count += 1;
        self.ops.push(Op::ClipPush { x, y, w, h, radius });
        err::OK
    }

    pub(crate) fn dl_clip_pop(&mut self) -> i32 {
        if let Err(c) = self.gate("dl_clip_pop") {
            return c;
        }
        if self.clip_depth == 0 {
            self.refuse("dl_clip_pop", err::E_DL_CLIP);
            return err::E_DL_CLIP;
        }
        self.clip_depth -= 1;
        self.op_count += 1;
        self.ops.push(Op::ClipPop);
        err::OK
    }

    pub(crate) fn text_style(&mut self, font: i32, size_px: f32, weight: i32, color: i32) -> i32 {
        if vy_abi::font::name(font).is_none() && !(1..=i32::from(u16::MAX)).contains(&font) {
            self.refuse("text_style", err::E_RESOURCE);
            return err::E_RESOURCE;
        }
        if !(size_px > 0.0 && size_px <= 512.0) {
            self.refuse("text_style", err::E_ARG);
            return err::E_ARG;
        }
        // The weight never fails: clamped to 1..=1000 like the host (SPEC-5.2.5).
        self.styles.push(Style {
            font,
            size_px,
            weight: vy_abi::weight::clamp(weight),
            color: color as u32,
        });
        self.styles.len() as i32
    }

    pub(crate) fn text_measure(&mut self, style_id: i32, max_w: f32, bytes: &[u8]) -> i64 {
        let Some(style) = self.style(style_id) else {
            self.refuse("text_measure", err::E_STYLE);
            return i64::from(err::E_STYLE);
        };
        match Self::text_arg(bytes, limits::MAX_TEXT_BYTES) {
            Ok(text) => {
                self.text_bytes += text.len() as u64;
                let (w, h) = self.measure(style, max_w, text);
                pack(w, h)
            }
            Err(c) => {
                self.refuse("text_measure", c);
                i64::from(c)
            }
        }
    }

    pub(crate) fn text_caret(&mut self, style_id: i32, bytes: &[u8], byte_offset: i32) -> i64 {
        let Some(style) = self.style(style_id) else {
            self.refuse("text_caret", err::E_STYLE);
            return i64::from(err::E_STYLE);
        };
        let text = match Self::text_arg(bytes, limits::MAX_TEXT_BYTES) {
            Ok(t) => t,
            Err(c) => {
                self.refuse("text_caret", c);
                return i64::from(c);
            }
        };
        if byte_offset < 0 {
            self.refuse("text_caret", err::E_ARG);
            return i64::from(err::E_ARG);
        }
        self.text_bytes += text.len() as u64;
        let off = (byte_offset as usize).min(text.len());
        let before = &text[..text.floor_char_boundary(off)];
        let line = before.rsplit('\n').next().unwrap_or("");
        let lines_before = before.matches('\n').count() as f32;
        let x = line.chars().count() as f32 * style.size_px * CHAR_WIDTH_FACTOR;
        pack(x, lines_before * style.size_px * LINE_HEIGHT_FACTOR)
    }

    pub(crate) fn key_down(&self, code: i32) -> i32 {
        i32::from(self.keys_down.contains(&code))
    }

    pub(crate) fn ime_begin(&mut self, x: f32, y: f32, w: f32, h: f32) -> i32 {
        if self.caps.ime {
            self.ime_rect = Some((x, y, w, h));
            err::OK
        } else {
            self.refuse("ime_begin", err::E_DENIED);
            err::E_DENIED
        }
    }

    /// `snd_sample`, refusing in the order of SPEC-F.2.2.
    pub(crate) fn snd_sample(&mut self, b: &[u8], len: i32, rate: i32) -> i32 {
        let fits = len >= 2
            && len % 2 == 0
            && len <= snd::MAX_SOUND_BYTES
            && (snd::MIN_RATE..=snd::MAX_RATE).contains(&rate)
            && b.len() == len as usize;
        if !fits {
            self.refuse("snd_sample", err::E_ARG);
            return err::E_ARG;
        }
        let held: usize = self.sounds.values().map(|s| s.0).sum();
        if self.sounds.len() + self.opened.len() >= snd::MAX_SOUNDS as usize
            || held + b.len() > snd::MAX_TOTAL_BYTES as usize
        {
            self.refuse("snd_sample", err::E_QUOTA);
            return err::E_QUOTA;
        }
        self.last_sound += 1;
        self.sounds.insert(self.last_sound, (b.len(), rate));
        self.last_sound
    }

    /// `snd_drop` (SPEC-F.2.3).
    pub(crate) fn snd_drop(&mut self, sound: i32) -> i32 {
        if self.sounds.remove(&sound).is_some() || self.opened.remove(&sound).is_some() {
            err::OK
        } else {
            self.refuse("snd_drop", err::E_ARG);
            err::E_ARG
        }
    }

    /// `snd_play`, refusing in the order of SPEC-F.2.4: the arguments,
    /// `play_refusal`, the plays of the frame. The mock plays nothing.
    pub(crate) fn snd_play(&mut self, sound: i32, left: i32, right: i32, pitch: i32) -> i32 {
        let fits = self.sounds.contains_key(&sound)
            && (0..=snd::MAX_GAIN).contains(&left)
            && (0..=snd::MAX_GAIN).contains(&right)
            && (snd::MIN_PITCH..=snd::MAX_PITCH).contains(&pitch);
        let code = if !fits {
            err::E_ARG
        } else if self.play_refusal != err::OK {
            self.play_refusal
        } else if self.plays_in_frame >= snd::MAX_PLAYS_PER_FRAME {
            err::E_QUOTA
        } else {
            self.plays_in_frame += 1;
            self.plays.push((sound, left, right, pitch));
            return err::OK;
        };
        self.refuse("snd_play", code);
        code
    }

    /// `snd_open`, refusing in the order of SPEC-M.2.2.
    pub(crate) fn snd_open(&mut self, id: i32) -> i32 {
        let shape = self.files.get(&id).map(|f| scene::Shape::read(f));
        let code = match shape {
            None => err::E_RESOURCE,
            Some(None) => err::E_ARG,
            Some(Some(_)) if self.sounds.len() + self.opened.len() >= snd::MAX_SOUNDS as usize => {
                err::E_QUOTA
            }
            Some(Some(shape)) => {
                self.last_sound += 1;
                let what = (shape.samples, shape.channels);
                self.opened.insert(self.last_sound, what);
                return self.last_sound;
            }
        };
        self.refuse("snd_open", code);
        code
    }

    /// `snd_scene`, refusing in the order of SPEC-M.3.2: the list and its
    /// sounds, `play_refusal`, the lists of the frame. The mock plays
    /// nothing.
    pub(crate) fn snd_scene(&mut self, b: &[u8], count: i32) -> i32 {
        let sound = |id: u32| {
            let id = id as i32;
            let made = self
                .sounds
                .get(&id)
                .map(|(bytes, _)| (*bytes as u32 / 2, 1));
            made.or_else(|| self.opened.get(&id).copied())
        };
        let fits = (0..=scene::MAX_VOICES).contains(&count)
            && scene::Scene::read(b).is_some_and(|list| {
                list.voices()
                    .all(|v| sound(v.sound).is_some_and(|(n, c)| v.fits(n, c)))
            });
        let code = if !fits {
            err::E_ARG
        } else if self.play_refusal != err::OK {
            self.play_refusal
        } else if self.lists_in_frame >= scene::MAX_SCENES_PER_FRAME {
            err::E_QUOTA
        } else {
            self.lists_in_frame += 1;
            self.sound_lists.push(b.to_vec());
            return err::OK;
        };
        self.refuse("snd_scene", code);
        code
    }

    /// `id_sign`, refusing in the order of SPEC-G.2.2: the capability,
    /// the challenge's length, a request that waits, `id_refusal`. The
    /// mock signs nothing.
    pub(crate) fn id_sign(&mut self, challenge: &[u8], len: i32) -> i32 {
        let code = if !self.caps.identity {
            err::E_DENIED
        } else if len <= 0 || len > vy_abi::id::MAX_CHALLENGE {
            err::E_ARG
        } else if self.id_waiting {
            err::E_RATE
        } else if self.id_refusal != err::OK {
            self.id_refusal
        } else {
            self.id_challenges.push(challenge.to_vec());
            self.id_waiting = true;
            return self.id_challenges.len() as i32;
        };
        self.refuse("id_sign", code);
        code
    }

    /// `msg_device`, `msg_seal` and `msg_open`, refusing as the client
    /// would in the order of SPEC-J.2.2 to SPEC-J.2.4 so far as the mock
    /// knows: the capability, the length, then `msg_refusal`.
    pub(crate) fn msg_request(&mut self, import: &'static str, bytes: &[u8], len: i32) -> i32 {
        use vy_abi::msg;
        let (least, most) = match import {
            "msg_device" => (2, 1 + msg::MAX_CHALLENGE),
            "msg_seal" => (1, msg::MAX_SEAL),
            _ => (1, msg::MAX_ENVELOPE),
        };
        let code = if !self.caps.messaging {
            err::E_DENIED
        } else if len < least || len > most {
            err::E_ARG
        } else if self.msg_refusal != err::OK {
            self.msg_refusal
        } else {
            self.msg_requests.push((import, bytes.to_vec()));
            return self.msg_requests.len() as i32;
        };
        self.refuse(import, code);
        code
    }

    /// A call of sealed text (SPEC-K.2.3 to SPEC-K.2.12): `sealed_refusal`
    /// when it is set; else recorded, and a request's id or 0.
    pub(crate) fn sealed(&mut self, import: &'static str, nums: &[f64], bytes: &[u8]) -> i32 {
        const REQUESTS: [&str; 4] = ["msg_hold", "msg_measure", "msg_talk", "msg_forward"];
        if self.sealed_refusal != err::OK {
            let code = self.sealed_refusal;
            self.refuse(import, code);
            return code;
        }
        self.sealed_calls
            .push((import, nums.to_vec(), bytes.to_vec()));
        if REQUESTS.contains(&import) {
            self.msg_requests.push((import, bytes.to_vec()));
            self.msg_requests.len() as i32
        } else {
            err::OK
        }
    }

    /// `pointer_lock`: recorded; `E_ARG` for `on` other than 0 or 1, and
    /// `lock_refusal` for a lock (SPEC-E.2.1). The mock never locks: a
    /// test delivers `POINTER_LOCK` itself.
    pub(crate) fn pointer_lock(&mut self, on: i32) -> i32 {
        self.lock_calls.push(on);
        match on {
            0 => err::OK,
            1 if self.lock_refusal != err::OK => {
                self.refuse("pointer_lock", self.lock_refusal);
                self.lock_refusal
            }
            1 => err::OK,
            _ => {
                self.refuse("pointer_lock", err::E_ARG);
                err::E_ARG
            }
        }
    }

    pub(crate) fn ime_end(&mut self) -> i32 {
        if self.caps.ime {
            self.ime_rect = None;
            err::OK
        } else {
            self.refuse("ime_end", err::E_DENIED);
            err::E_DENIED
        }
    }

    /// Give the open request `id` its response body, for `fetch_read`.
    /// False when the page has no such request open.
    pub fn answer_fetch(&mut self, id: i32, body: Vec<u8>) -> bool {
        match self.fetches.iter_mut().find(|f| f.id == id) {
            Some(f) => {
                f.answer = Some(body);
                f.read = 0;
                true
            }
            None => false,
        }
    }

    pub(crate) fn fetch_begin(&mut self, method: i32, url: &[u8], body: &[u8]) -> i32 {
        if !self.caps.net {
            self.refuse("fetch_begin", err::E_DENIED);
            return err::E_DENIED;
        }
        if !(0..=3).contains(&method) {
            self.refuse("fetch_begin", err::E_ARG);
            return err::E_ARG;
        }
        if self.fetches.len() >= vy_abi::limits::MAX_OPEN_FETCHES as usize {
            self.refuse("fetch_begin", err::E_RATE);
            return err::E_RATE;
        }
        self.last_fetch += 1;
        self.fetches.push(Fetch {
            id: self.last_fetch,
            method,
            url: String::from_utf8_lossy(url).into_owned(),
            body: body.to_vec(),
            answer: None,
            read: 0,
        });
        self.last_fetch
    }

    pub(crate) fn fetch_poll(&mut self, req: i32) -> i32 {
        if !self.caps.net {
            self.refuse("fetch_poll", err::E_DENIED);
            return err::E_DENIED;
        }
        match self.fetches.iter().find(|f| f.id == req) {
            Some(f) => i32::from(f.answer.is_some()),
            None => err::E_ARG,
        }
    }

    pub(crate) fn fetch_read(&mut self, req: i32, dst: &mut [u8]) -> i32 {
        if !self.caps.net {
            self.refuse("fetch_read", err::E_DENIED);
            return err::E_DENIED;
        }
        let Some(i) = self.fetches.iter().position(|f| f.id == req) else {
            return err::E_ARG;
        };
        let f = &mut self.fetches[i];
        let Some(answer) = &f.answer else {
            return err::E_ARG;
        };
        if dst.is_empty() {
            // As the host: nothing can be read into no buffer, and the
            // request stays open (it is the read that returns 0 at the
            // end of the body that closes it).
            self.refuse("fetch_read", err::E_ARG);
            return err::E_ARG;
        }
        let n = (answer.len() - f.read).min(dst.len());
        dst[..n].copy_from_slice(&answer[f.read..f.read + n]);
        f.read += n;
        if n == 0 {
            // The end of the body closes the request (SPEC-5.2.7).
            self.fetches.remove(i);
        }
        n as i32
    }

    pub(crate) fn fetch_cancel(&mut self, req: i32) -> i32 {
        if !self.caps.net {
            self.refuse("fetch_cancel", err::E_DENIED);
            return err::E_DENIED;
        }
        match self.fetches.iter().position(|f| f.id == req) {
            Some(i) => {
                self.fetches.remove(i);
                err::OK
            }
            None => err::E_ARG,
        }
    }

    pub(crate) fn state_put(&mut self, key: &[u8], val: &[u8]) -> i32 {
        if !self.caps.storage {
            self.refuse("state_put", err::E_DENIED);
            return err::E_DENIED;
        }
        if key.len() > limits::MAX_STATE_KEY_BYTES as usize
            || val.len() > limits::MAX_STATE_VALUE_BYTES as usize
        {
            self.refuse("state_put", err::E_ARG);
            return err::E_ARG;
        }
        let others = self.state.iter().filter(|(k, _)| k.as_slice() != key);
        let all: usize = others.map(|(k, v)| k.len() + v.len()).sum();
        if self
            .state_quota
            .is_some_and(|most| all + key.len() + val.len() > most)
        {
            self.refuse("state_put", err::E_QUOTA);
            return err::E_QUOTA;
        }
        self.state.insert(key.to_vec(), val.to_vec());
        err::OK
    }

    pub(crate) fn state_get(&mut self, key: &[u8], dst: &mut [u8]) -> i32 {
        if !self.caps.storage {
            self.refuse("state_get", err::E_DENIED);
            return err::E_DENIED;
        }
        if key.len() > limits::MAX_STATE_KEY_BYTES as usize {
            self.refuse("state_get", err::E_ARG);
            return err::E_ARG;
        }
        match self.state.get(key) {
            Some(v) => {
                let n = v.len().min(dst.len());
                dst[..n].copy_from_slice(&v[..n]);
                v.len() as i32
            }
            None => err::E_RESOURCE,
        }
    }

    pub(crate) fn state_delete(&mut self, key: &[u8]) -> i32 {
        if !self.caps.storage {
            self.refuse("state_delete", err::E_DENIED);
            return err::E_DENIED;
        }
        if key.len() > limits::MAX_STATE_KEY_BYTES as usize {
            self.refuse("state_delete", err::E_ARG);
            return err::E_ARG;
        }
        self.state.remove(key);
        err::OK
    }

    pub(crate) fn navigate(&mut self, url: &[u8], replace: i32) -> i32 {
        let url = String::from_utf8_lossy(url).into_owned();
        if url.starts_with("vy://") || url.starts_with("https://") {
            self.navigations.push((url, replace != 0));
            err::OK
        } else {
            self.refuse("navigate", err::E_ARG);
            err::E_ARG
        }
    }

    pub(crate) fn link_register(
        &mut self,
        id: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        url: &[u8],
    ) -> i32 {
        if url.len() > limits::MAX_URL_BYTES as usize {
            self.refuse("link_register", err::E_ARG);
            return err::E_ARG;
        }
        let url = String::from_utf8_lossy(url).into_owned();
        if let Some(l) = self.links.iter_mut().find(|l| l.0 == id) {
            *l = (id, x, y, w, h, url);
        } else if self.links.len() < limits::MAX_LINKS_PER_FRAME as usize {
            self.links.push((id, x, y, w, h, url));
        } else {
            self.refuse("link_register", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        err::OK
    }

    pub(crate) fn now_ms(&self) -> i64 {
        self.now_ms
    }

    pub(crate) fn random(&mut self, dst: &mut [u8]) -> i32 {
        for chunk in dst.chunks_mut(8) {
            let mut x = self.rng;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.rng = x;
            let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
        err::OK
    }

    pub(crate) fn clipboard_read(&mut self, dst: &mut [u8]) -> i32 {
        if !self.caps.clipboard {
            self.refuse("clipboard_read", err::E_DENIED);
            return err::E_DENIED;
        }
        // The mock has no clock: every read counts as within a gesture.
        // An empty `dst` asks for the length; otherwise the whole
        // clipboard is copied or nothing is (SPEC-5.2.12).
        let b = self.clipboard.as_bytes();
        if dst.is_empty() {
            return b.len() as i32;
        }
        if b.len() > dst.len() {
            self.refuse("clipboard_read", err::E_ARG);
            return err::E_ARG;
        }
        dst[..b.len()].copy_from_slice(b);
        b.len() as i32
    }

    pub(crate) fn clipboard_write(&mut self, bytes: &[u8]) -> i32 {
        // During the copy gesture a write needs no capability (SPEC-8.2.4).
        if !self.caps.clipboard && !self.copy_gesture {
            self.refuse("clipboard_write", err::E_DENIED);
            return err::E_DENIED;
        }
        if bytes.len() > limits::MAX_CLIPBOARD_BYTES as usize {
            self.refuse("clipboard_write", err::E_ARG);
            return err::E_ARG;
        }
        self.clipboard = String::from_utf8_lossy(bytes).into_owned();
        err::OK
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sem_node(
        &mut self,
        id: i32,
        parent_id: i32,
        role: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bytes: &[u8],
    ) -> i32 {
        if vy_abi::role::name(role).is_none() {
            self.refuse("sem_node", err::E_ARG);
            return err::E_ARG;
        }
        if self.sem.len() >= limits::MAX_SEM_NODES_PER_FRAME as usize {
            self.refuse("sem_node", err::E_DL_FULL);
            return err::E_DL_FULL;
        }
        // One node per id and frame (SPEC-5.2.13).
        if self.sem.iter().any(|n| n.id == id) {
            self.refuse("sem_node", err::E_ARG);
            return err::E_ARG;
        }
        let text = match Self::text_arg(bytes, limits::MAX_SEM_TEXT_BYTES) {
            Ok(t) => t,
            Err(c) => {
                self.refuse("sem_node", c);
                return c;
            }
        };
        self.sem.push(SemNode {
            id,
            parent_id,
            role,
            x,
            y,
            w,
            h,
            text: text.into(),
        });
        err::OK
    }

    /// Start a new frame as the runtime does before `vy_frame`: the semantic
    /// tree of the previous frame is dropped (SPEC-10.1.1). `dl_begin` does
    /// this too; call it directly for a tree built from events alone.
    pub fn new_frame(&mut self) {
        self.sem.clear();
    }
}

/// Pack a measurement as `dl_text` and `text_measure` do: each half at most
/// 2³¹ − 1, so the value is never negative (SPEC-5.2.4, SPEC-5.2.5).
fn pack(w: f32, h: f32) -> i64 {
    let half = |v: f32| (f64::from(v) * 100.0).round().clamp(0.0, 2_147_483_647.0) as i64;
    (half(w) << 32) | half(h)
}
