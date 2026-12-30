//! ABI constants shared by the Vy host and Vy modules.
//!
//! Everything in this crate is normative and traced to `SPEC.md`. The numeric
//! values never change within 1.x (SPEC-5.3.5, SPEC-A.1.1, SPEC-A.2.1).
#![no_std]
#![deny(missing_docs)]

#[cfg(test)]
extern crate std;

pub mod scene;

/// ABI major version.
pub const ABI_MAJOR: u32 = 1;
/// ABI minor version: 10 since the additions of SPEC appendix M
/// (SPEC-M.1.1).
pub const ABI_MINOR: u32 = 10;
/// Value returned by the `abi_version` import: `MAJOR * 100 + MINOR` (SPEC-5.2.1).
pub const ABI_VERSION: i32 = (ABI_MAJOR * 100 + ABI_MINOR) as i32;
/// Import namespace every module import must use (SPEC-4.2.2).
pub const IMPORT_MODULE: &str = "vy";

/// Status codes returned by host imports (SPEC appendix A, SPEC-A.1.1).
pub mod err {
    /// Success.
    pub const OK: i32 = 0;
    /// Capability missing or revoked.
    pub const E_DENIED: i32 = -1;
    /// Invalid argument (pointer outside memory, negative length).
    pub const E_ARG: i32 = -2;
    /// Module memory cap reached.
    pub const E_OOM: i32 = -3;
    /// Storage quota exhausted.
    pub const E_QUOTA: i32 = -4;
    /// Network or call rate limit exceeded.
    pub const E_RATE: i32 = -5;
    /// Display list call outside `dl_begin`/`dl_end`.
    pub const E_DL_STATE: i32 = -10;
    /// 65 536 opcodes reached.
    pub const E_DL_FULL: i32 = -11;
    /// Clip stack deeper than 32 or pop without push.
    pub const E_DL_CLIP: i32 = -12;
    /// Unknown resource id or wrong type.
    pub const E_RESOURCE: i32 = -20;
    /// Unknown style id.
    pub const E_STYLE: i32 = -21;
    /// Origin not listed in the manifest's `net` capability.
    pub const E_ORIGIN: i32 = -30;
    /// Transport error.
    pub const E_NET: i32 = -31;
    /// Response larger than 64 MB.
    pub const E_TOO_LARGE: i32 = -32;
    /// Call requires a user gesture within 1 s.
    pub const E_GESTURE: i32 = -40;

    /// Every status code with its name, in the order of appendix A.
    pub const ALL: [(i32, &str); 15] = [
        (OK, "OK"),
        (E_DENIED, "E_DENIED"),
        (E_ARG, "E_ARG"),
        (E_OOM, "E_OOM"),
        (E_QUOTA, "E_QUOTA"),
        (E_RATE, "E_RATE"),
        (E_DL_STATE, "E_DL_STATE"),
        (E_DL_FULL, "E_DL_FULL"),
        (E_DL_CLIP, "E_DL_CLIP"),
        (E_RESOURCE, "E_RESOURCE"),
        (E_STYLE, "E_STYLE"),
        (E_ORIGIN, "E_ORIGIN"),
        (E_NET, "E_NET"),
        (E_TOO_LARGE, "E_TOO_LARGE"),
        (E_GESTURE, "E_GESTURE"),
    ];

    /// Name of a status code, or `None` for a code 1.0 does not define.
    pub fn name(code: i32) -> Option<&'static str> {
        ALL.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
    }
}

/// Event kinds delivered through `vy_event` (SPEC appendix A, SPEC-A.2.1).
pub mod event {
    /// Pointer moved: a = x*100, b = y*100, c = buttons, d = modifiers.
    pub const POINTER_MOVE: i32 = 1;
    /// Pointer button pressed.
    pub const POINTER_DOWN: i32 = 2;
    /// Pointer button released.
    pub const POINTER_UP: i32 = 3;
    /// Scroll: a = dx*100, b = dy*100, c = 0 pixels / 1 lines, d = modifiers.
    pub const SCROLL: i32 = 4;
    /// Key pressed: a = USB HID keycode, b = modifiers, c = repeat.
    pub const KEY_DOWN: i32 = 5;
    /// Key released.
    pub const KEY_UP: i32 = 6;
    /// Committed text: a = ptr, b = len (written via `vy_alloc`).
    pub const TEXT_INPUT: i32 = 7;
    /// IME composition in progress: a = ptr, b = len, c = caret.
    pub const IME_COMPOSE: i32 = 8;
    /// The pointer left the page's area; no arguments. Until the next
    /// `POINTER_MOVE` the page has no pointer position.
    pub const POINTER_LEAVE: i32 = 9;
    /// Focus change: a = semantic node id, b = 1 in / 0 out, c = 0 mouse / 1 keyboard.
    pub const FOCUS: i32 = 10;
    /// Fetch finished: a = req_id, b = status or error, c = bytes.
    pub const FETCH_DONE: i32 = 20;
    /// Visibility: a = 1 visible / 0 hidden.
    pub const VISIBILITY: i32 = 30;
    /// Frame budget warning: a = ms used, b = ms allowed, c = 1 if final warning.
    pub const BUDGET: i32 = 31;
    /// Capability granted or revoked: a = capability id, b = 1 granted / 0 revoked.
    pub const CAPABILITY: i32 = 32;

    /// One event kind as appendix A lists it: number, name and what
    /// `a`..`d` carry (`-` for an unused argument).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Kind {
        /// The `kind` argument of `vy_event`.
        pub kind: i32,
        /// Name as the spec writes it.
        pub name: &'static str,
        /// Meaning of `a`, `b`, `c` and `d`.
        pub args: [&'static str; 4],
    }

    /// Every kind of 1.0 in numeric order (SPEC-A.2.1).
    pub const ALL: [Kind; 14] = [
        Kind {
            kind: POINTER_MOVE,
            name: "POINTER_MOVE",
            args: ["x × 100", "y × 100", "knappar", "modifierare"],
        },
        Kind {
            kind: POINTER_DOWN,
            name: "POINTER_DOWN",
            args: ["x × 100", "y × 100", "knapp", "modifierare"],
        },
        Kind {
            kind: POINTER_UP,
            name: "POINTER_UP",
            args: ["x × 100", "y × 100", "knapp", "modifierare"],
        },
        Kind {
            kind: SCROLL,
            name: "SCROLL",
            args: ["dx × 100", "dy × 100", "0 pixlar / 1 rader", "modifierare"],
        },
        Kind {
            kind: KEY_DOWN,
            name: "KEY_DOWN",
            args: ["keycode (USB HID)", "modifierare", "repeat", "-"],
        },
        Kind {
            kind: KEY_UP,
            name: "KEY_UP",
            args: ["keycode", "modifierare", "-", "-"],
        },
        Kind {
            kind: TEXT_INPUT,
            name: "TEXT_INPUT",
            args: ["ptr", "len", "-", "-"],
        },
        Kind {
            kind: IME_COMPOSE,
            name: "IME_COMPOSE",
            args: ["ptr", "len", "markör", "-"],
        },
        Kind {
            kind: POINTER_LEAVE,
            name: "POINTER_LEAVE",
            args: ["-", "-", "-", "-"],
        },
        Kind {
            kind: FOCUS,
            name: "FOCUS",
            args: ["nod-id", "1 in / 0 ut", "0 mus / 1 tangentbord", "-"],
        },
        Kind {
            kind: FETCH_DONE,
            name: "FETCH_DONE",
            args: ["req_id", "HTTP-status eller negativ felkod", "bytes", "-"],
        },
        Kind {
            kind: VISIBILITY,
            name: "VISIBILITY",
            args: ["1 synlig / 0 gömd", "-", "-", "-"],
        },
        Kind {
            kind: BUDGET,
            name: "BUDGET",
            args: ["ms använt", "ms tillåtet", "1 = sista varningen", "-"],
        },
        Kind {
            kind: CAPABILITY,
            name: "CAPABILITY",
            args: ["capability-id", "1 beviljad / 0 återkallad", "-", "-"],
        },
    ];

    /// Name of a kind, or `None` for one 1.0 does not define.
    pub fn name(kind: i32) -> Option<&'static str> {
        ALL.iter().find(|k| k.kind == kind).map(|k| k.name)
    }

    /// The mouse was locked for the page or let go (SPEC-E.2.2): a = 1
    /// locked / 0 let go, b = why it was let go ([`super::lock`]). Since
    /// ABI 1.2.
    pub const POINTER_LOCK: i32 = 11;
    /// The mouse moved while locked (SPEC-E.2.3): a = dx*100, b = dy*100,
    /// c = buttons, d = modifiers. Since ABI 1.2.
    pub const POINTER_DELTA: i32 = 12;

    /// The kinds ABI 1.2 adds, in numeric order (SPEC appendix E).
    pub const ADDED_1_2: [Kind; 2] = [
        Kind {
            kind: POINTER_LOCK,
            name: "POINTER_LOCK",
            args: ["1 låst / 0 släppt", "varför den släpptes", "-", "-"],
        },
        Kind {
            kind: POINTER_DELTA,
            name: "POINTER_DELTA",
            args: ["dx × 100", "dy × 100", "knappar", "modifierare"],
        },
    ];

    /// The client's answer to `id_sign` (SPEC-G.2.3): a = the request's
    /// id, b = 0 or an error code, c = ptr and d = len of the assertion
    /// (written via `vy_alloc`), both 0 with an error. Since ABI 1.4.
    pub const ID_SIGNED: i32 = 21;

    /// The kinds ABI 1.4 adds, in numeric order (SPEC appendix G).
    pub const ADDED_1_4: [Kind; 1] = [Kind {
        kind: ID_SIGNED,
        name: "ID_SIGNED",
        args: ["begärans id", "0, eller en felkod", "ptr", "len"],
    }];

    /// The client's answer to `msg_device`, `msg_seal` and `msg_open`
    /// (SPEC-J.2.5): a = the request's id, b = 0 or an error code, c =
    /// ptr and d = len of the answer (written via `vy_alloc`), both 0 with
    /// an error. Since ABI 1.7.
    pub const MSG_DONE: i32 = 22;

    /// The kinds ABI 1.7 adds, in numeric order (SPEC appendix J).
    pub const ADDED_1_7: [Kind; 1] = [Kind {
        kind: MSG_DONE,
        name: "MSG_DONE",
        args: ["begärans id", "0, eller en felkod", "ptr", "len"],
    }];

    /// The height of a sealed letter (SPEC-K.2.4): a = the request's id,
    /// b = 0 or an error code, c = the height × 100, rounded up, d = the
    /// width it was measured at. Since ABI 1.8.
    pub const MSG_SIZE: i32 = 23;
    /// What the client's compose box sent (SPEC-K.2.8): a = the talk's
    /// handle, b = 0 or an error code, c = ptr and d = len of the answer.
    /// Since ABI 1.8.
    pub const MSG_SENT: i32 = 24;
    /// The search hit the user went to (SPEC-K.2.9): a = the letter's
    /// handle, b = its y in the letter × 100. Since ABI 1.8.
    pub const MSG_SHOW: i32 = 25;

    /// The kinds ABI 1.8 adds, in numeric order (SPEC appendix K).
    pub const ADDED_1_8: [Kind; 3] = [
        Kind {
            kind: MSG_SIZE,
            name: "MSG_SIZE",
            args: [
                "begärans id",
                "0, eller en felkod",
                "höjd × 100",
                "bredden den mättes vid",
            ],
        },
        Kind {
            kind: MSG_SENT,
            name: "MSG_SENT",
            args: ["samtalets handtag", "0, eller en felkod", "ptr", "len"],
        },
        Kind {
            kind: MSG_SHOW,
            name: "MSG_SHOW",
            args: ["brevets handtag", "y × 100 i brevet", "0", "0"],
        },
    ];

    /// The gamepad's whole state (SPEC-L.33.1): a = the buttons that are
    /// down ([`super::pad`]), b = the left stick and c = the right, d = the
    /// triggers, each two halves of 16 bits. Since ABI 1.9.
    pub const PAD: i32 = 13;

    /// The kinds ABI 1.9 adds, in numeric order (SPEC appendix L).
    pub const ADDED_1_9: [Kind; 1] = [Kind {
        kind: PAD,
        name: "PAD",
        args: [
            "knappar",
            "vänster spak: x, y",
            "höger spak: x, y",
            "avtryckare: vänster, höger",
        ],
    }];

    /// Name of a kind of any minor version, or `None`.
    pub fn name_any(kind: i32) -> Option<&'static str> {
        name(kind).or_else(|| {
            ADDED_1_2
                .iter()
                .chain(&ADDED_1_4)
                .chain(&ADDED_1_7)
                .chain(&ADDED_1_8)
                .chain(&ADDED_1_9)
                .find(|k| k.kind == kind)
                .map(|k| k.name)
        })
    }
}

/// `b` of a `POINTER_LOCK` with `a = 0`: why the lock ended (SPEC appendix
/// E). Since ABI 1.2.
pub mod lock {
    /// The page let go, or asked and let go before it was given.
    pub const BY_PAGE: i32 = 0;
    /// The user pressed Escape.
    pub const BY_USER: i32 = 1;
    /// The client took the mouse back: the window lost focus, the tab was
    /// hidden or another shown, or the client asks the user something.
    pub const BY_CLIENT: i32 = 2;
    /// The lock cannot be given now: the tab is not shown in a focused
    /// window, the client waits for the user's answer, or the request
    /// failed the client's own checks. A later request may be given it.
    pub const UNAVAILABLE: i32 = 3;
    /// The lock cannot be given in this client at all.
    pub const UNSUPPORTED: i32 = 4;

    /// What each value means, in value order.
    pub const NAMES: [(i32, &str); 5] = [
        (BY_PAGE, "sidan släppte låset, eller bad om det och släppte det igen innan det gavs"),
        (BY_USER, "användaren släppte det med Escape"),
        (
            BY_CLIENT,
            "klienten tog tillbaka musen: fönstret tappade fokus, fliken doldes eller byttes, eller klienten frågar användaren om något",
        ),
        (UNAVAILABLE, "låset kan inte ges nu"),
        (UNSUPPORTED, "låset kan inte ges i den här klienten"),
    ];
}

/// The gamepad in a `PAD` event (SPEC appendix L.33). Since ABI 1.9.
pub mod pad {
    /// The lower of the four (A, cross).
    pub const SOUTH: i32 = 1;
    /// The right of the four (B, circle).
    pub const EAST: i32 = 1 << 1;
    /// The left of the four (X, square).
    pub const WEST: i32 = 1 << 2;
    /// The upper of the four (Y, triangle).
    pub const NORTH: i32 = 1 << 3;
    /// The left shoulder button.
    pub const LEFT_SHOULDER: i32 = 1 << 4;
    /// The right shoulder button.
    pub const RIGHT_SHOULDER: i32 = 1 << 5;
    /// The left of the two in the middle (view, select).
    pub const SELECT: i32 = 1 << 6;
    /// The right of the two in the middle (menu, start).
    pub const START: i32 = 1 << 7;
    /// The left stick pressed in.
    pub const LEFT_STICK: i32 = 1 << 8;
    /// The right stick pressed in.
    pub const RIGHT_STICK: i32 = 1 << 9;
    /// The directional pad, up.
    pub const UP: i32 = 1 << 10;
    /// The directional pad, down.
    pub const DOWN: i32 = 1 << 11;
    /// The directional pad, left.
    pub const LEFT: i32 = 1 << 12;
    /// The directional pad, right.
    pub const RIGHT: i32 = 1 << 13;

    /// Every button there is; the bits above are 0.
    pub const BUTTONS: i32 = (1 << 14) - 1;

    /// What each button is, in bit order.
    pub const NAMES: [(i32, &str); 14] = [
        (SOUTH, "nedre (A, kryss)"),
        (EAST, "högra (B, cirkel)"),
        (WEST, "vänstra (X, fyrkant)"),
        (NORTH, "övre (Y, triangel)"),
        (LEFT_SHOULDER, "vänster axelknapp"),
        (RIGHT_SHOULDER, "höger axelknapp"),
        (SELECT, "den vänstra mittknappen (visa, välj)"),
        (START, "den högra mittknappen (meny, start)"),
        (LEFT_STICK, "vänster spak intryckt"),
        (RIGHT_STICK, "höger spak intryckt"),
        (UP, "styrkors upp"),
        (DOWN, "styrkors ned"),
        (LEFT, "styrkors vänster"),
        (RIGHT, "styrkors höger"),
    ];

    /// A stick all the way to one side, and a trigger all the way in.
    pub const FULL: i32 = 32767;

    /// Two halves in one argument: the first in the lower 16 bits, the
    /// second in the upper, each clamped to `low..=FULL`.
    const fn pair(first: i32, second: i32, low: i32) -> i32 {
        const fn clamp(v: i32, low: i32) -> i32 {
            if v < low {
                low
            } else if v > FULL {
                FULL
            } else {
                v
            }
        }
        (clamp(first, low) & 0xFFFF) | (clamp(second, low) << 16)
    }

    /// `b` or `c` of a `PAD`: a stick's x to the right and y down, each
    /// clamped to −[`FULL`]..=[`FULL`].
    pub const fn stick(x: i32, y: i32) -> i32 {
        pair(x, y, -FULL)
    }

    /// `d` of a `PAD`: the triggers, each clamped to 0..=[`FULL`].
    pub const fn triggers(left: i32, right: i32) -> i32 {
        pair(left, right, 0)
    }

    /// The two halves of `b`, `c` or `d`.
    pub const fn halves(v: i32) -> (i32, i32) {
        (v as i16 as i32, v >> 16)
    }

    /// The four arguments with everything outside the table cut to its
    /// limits: no other button, no stick beyond its way, no negative
    /// trigger.
    pub const fn clamped(state: [i32; 4]) -> [i32; 4] {
        let (lx, ly) = halves(state[1]);
        let (rx, ry) = halves(state[2]);
        let (l, r) = halves(state[3]);
        [
            state[0] & BUTTONS,
            stick(lx, ly),
            stick(rx, ry),
            triggers(l, r),
        ]
    }
}

/// `level` argument of `log` (SPEC-5.2.1). A value outside 0..=3 is logged
/// as `ERROR`: a log call never fails on its level.
pub mod level {
    /// Development chatter.
    pub const DEBUG: i32 = 0;
    /// Normal operation.
    pub const INFO: i32 = 1;
    /// Something is off but the page goes on.
    pub const WARN: i32 = 2;
    /// The page cannot do what it meant to.
    pub const ERROR: i32 = 3;
    /// Highest level.
    pub const MAX: i32 = 3;

    /// Names in level order (SPEC-5.2.1).
    pub const NAMES: [&str; 4] = ["debug", "info", "warn", "error"];

    /// The level a host records a `log` call at: the argument when it is
    /// one of the four, else `ERROR` (SPEC-5.2.1).
    pub const fn clamp(level: i32) -> i32 {
        if level >= DEBUG && level <= MAX {
            level
        } else {
            MAX
        }
    }

    /// Name of a level after [`clamp`].
    pub fn name(level: i32) -> &'static str {
        NAMES[clamp(level) as usize]
    }
}

/// `method` argument of `fetch_begin` (SPEC-5.2.7). Any other value is
/// `E_ARG` and no request is made.
pub mod method {
    /// `GET`.
    pub const GET: i32 = 0;
    /// `POST`.
    pub const POST: i32 = 1;
    /// `PUT`.
    pub const PUT: i32 = 2;
    /// `DELETE`.
    pub const DELETE: i32 = 3;
    /// Highest valid method.
    pub const MAX: i32 = 3;

    /// HTTP method names in value order (SPEC-5.2.7).
    pub const NAMES: [&str; 4] = ["GET", "POST", "PUT", "DELETE"];

    /// HTTP method name of a value, or `None` outside 0..=3.
    pub fn name(method: i32) -> Option<&'static str> {
        if (GET..=MAX).contains(&method) {
            Some(NAMES[method as usize])
        } else {
            None
        }
    }
}

/// Built-in font roles: the negative `font_resource_id` values `text_style`
/// takes (SPEC-5.2.5, SPEC-6.4.2). A positive id names a font resource of
/// the package (SPEC-4.5.1); 0 is the module and never a font.
pub mod font {
    /// Proportional sans-serif.
    pub const SANS: i32 = -1;
    /// Proportional serif.
    pub const SERIF: i32 = -2;
    /// Monospace.
    pub const MONO: i32 = -3;
    /// The host's interface face.
    pub const UI: i32 = -4;
    /// Emoji.
    pub const EMOJI: i32 = -5;
    /// Lowest (most negative) role id.
    pub const MIN: i32 = -5;

    /// Role names in id order, from `SANS` (−1) to `EMOJI` (−5) (SPEC-6.4.2).
    pub const NAMES: [&str; 5] = ["sans", "serif", "mono", "ui", "emoji"];

    /// Name of a built-in role, or `None` for an id that is not one.
    pub fn name(id: i32) -> Option<&'static str> {
        if (MIN..=SANS).contains(&id) {
            Some(NAMES[(-id - 1) as usize])
        } else {
            None
        }
    }
}

/// `weight` argument of `text_style` (SPEC-5.2.5): 1..=1000 as CSS numbers
/// it. The host clamps a value outside the range and draws with the face
/// whose weight is nearest the requested one, the heavier on a tie.
pub mod weight {
    /// Lightest weight.
    pub const MIN: i32 = 1;
    /// Heaviest weight.
    pub const MAX: i32 = 1000;
    /// Regular text.
    pub const NORMAL: i32 = 400;
    /// Bold text.
    pub const BOLD: i32 = 700;

    /// The weight a host shapes with: the argument clamped to 1..=1000.
    pub const fn clamp(weight: i32) -> i32 {
        if weight < MIN {
            MIN
        } else if weight > MAX {
            MAX
        } else {
            weight
        }
    }

    /// The face a host picks for `weight` among the weights it has for a
    /// role: the nearest, and the heavier when two are equally near
    /// (SPEC-5.2.5). `None` only for an empty list.
    pub fn nearest(weight: i32, available: &[i32]) -> Option<i32> {
        let want = clamp(weight);
        let mut best: Option<i32> = None;
        for &have in available {
            best = Some(match best {
                None => have,
                Some(b) => {
                    let (db, dh) = ((b - want).abs(), (have - want).abs());
                    if dh < db || (dh == db && have > b) {
                        have
                    } else {
                        b
                    }
                }
            });
        }
        best
    }
}

/// `fit` argument of `dl_image` (SPEC-5.2.3) and the `fit` field of the
/// `IMAGE` opcode (SPEC-C.1.1). Any other value is `E_ARG`.
pub mod fit {
    /// Scale uniformly so the image covers the rectangle; crop the overflow.
    pub const COVER: i32 = 0;
    /// Scale uniformly so the whole image fits inside the rectangle; letterbox.
    pub const CONTAIN: i32 = 1;
    /// Scale each axis independently to the rectangle.
    pub const STRETCH: i32 = 2;
    /// Highest valid fit.
    pub const MAX: i32 = 2;
}

/// `flags` of `dl_sprite` and `SPRITE` (SPEC-D.3.3), since ABI 1.1.
pub mod sprite {
    /// Bit 0: mirror horizontally, left for right.
    pub const MIRROR_X: i32 = 1;
    /// Bit 1: mirror vertically, top for bottom.
    pub const MIRROR_Y: i32 = 2;
    /// Every bit that means something; any other bit set is `E_ARG`
    /// (SPEC-D.2.2).
    pub const KNOWN: i32 = MIRROR_X | MIRROR_Y;
    /// Largest magnitude of `x`, `y`, `w` and `h` of a `SPRITE` that is
    /// drawn (SPEC-D.3.4): 2^24.
    pub const MAX_MAGNITUDE: f32 = 16_777_216.0;
    /// Largest magnitude of an edge of the destination in physical pixels
    /// of a `SPRITE` that is drawn (SPEC-D.3.4): 2^31.
    pub const MAX_EDGE: f32 = 2_147_483_648.0;
}

/// The 3D layer, since ABI 1.1 (SPEC appendix D.4–D.7).
pub mod m3 {
    /// `flags` bit 0 of `dl_mesh` and `MESH`: drawn as its colour, without
    /// light or shadow, but with fog (SPEC-D.6.2, SPEC-D.7.4).
    pub const UNLIT: i32 = 1;
    /// Bit 1: casts a shadow (SPEC-D.7.5).
    pub const CASTS: i32 = 2;
    /// Bit 2: receives shadows (SPEC-D.7.5).
    pub const RECEIVES: i32 = 4;
    /// Every bit that means something; any other bit set is `E_ARG`
    /// (SPEC-D.5.4).
    pub const KNOWN: i32 = UNLIT | CASTS | RECEIVES;
    /// What `m3_model` reads at `ptr`, little-endian (SPEC-D.5.1): the
    /// header, `n` vertices of [`VERTEX_FIELDS`] and `k` indices.
    pub const MODEL_FIELDS: &str = "n: u32; k: u32; n × hörn; k × index: u16";
    /// The fields of a vertex in a model, in order (SPEC-D.5.1): position,
    /// normal, image coordinate and colour, and a byte that is 0.
    pub const VERTEX_FIELDS: &str = "x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8";
    /// What `dl_mesh` reads at `ptr`, little-endian (SPEC-D.5.4): as the
    /// fields of `MESH` after the model, but `image` and `flags` are `i32`.
    pub const MESH_ARG_FIELDS: &str = "m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32";
    /// Bytes of a model's header: `n: u32`, `k: u32` (SPEC-D.5.1).
    pub const MODEL_HEADER_BYTES: u32 = 8;
    /// Bytes of a vertex: position, normal, image coordinate (`f32`) and
    /// colour (`u8` r, g, b, 0) (SPEC-D.5.1).
    pub const VERTEX_BYTES: u32 = 36;
    /// Most vertices in a model (SPEC-D.5.1).
    pub const MAX_VERTICES: u32 = 65_536;
    /// Most indices in a model (SPEC-D.5.1).
    pub const MAX_INDICES: u32 = 3_000_000;
    /// Largest `len` of `m3_model`: a call over it copies nothing (SPEC-D.5.1).
    pub const MAX_MODEL_BYTES: u32 =
        MODEL_HEADER_BYTES + VERTEX_BYTES * MAX_VERTICES + 2 * MAX_INDICES;
    /// Largest magnitude of a position, normal, image coordinate, matrix
    /// entry or scene value (SPEC-D.5.1, SPEC-D.5.4, SPEC-D.6.1): 2^20.
    pub const MAX_MAGNITUDE: f32 = 1_048_576.0;
    /// Most living models of an instance (SPEC-D.4.4).
    pub const MAX_MODELS: u32 = 4096;
    /// Most bytes of living models of an instance, as the sum of their
    /// `len` (SPEC-D.4.4): 64 MiB.
    pub const MAX_MODELS_BYTES: u64 = 64 << 20;
    /// Most `MESH` in a list (SPEC-D.4.3).
    pub const MAX_MESHES: u32 = 4096;
    /// Most triangles of the models of a list's `MESH` (SPEC-D.4.3).
    pub const MAX_TRIANGLES: u64 = 1_000_000;
    /// Most vertices of the models of a list's `MESH` (SPEC-D.4.3).
    pub const MAX_LIST_VERTICES: u64 = 1_000_000;
    /// Least `shadow_r` and `shadow_reach` of a `SCENE`, 2^-20
    /// (SPEC-D.6.1): the sun's view divides by them.
    pub const MIN_SHADOW_SIZE: f32 = 1.0 / 1_048_576.0;
    /// Least `near` of a `SCENE`, 2^-20 (SPEC-D.6.1): the window divides
    /// by a depth that is at least `near`, and with this floor and
    /// [`MAX_MAGNITUDE`] no point lands at infinity.
    pub const MIN_NEAR: f32 = 1.0 / 1_048_576.0;
    /// The last id `m3_model` gives, 2^31 - 1 (SPEC-D.5.1): an id is
    /// returned as an `i32`, and a greater one would read as an error.
    pub const LAST_MODEL_ID: u32 = i32::MAX as u32;
    /// Bytes `dl_scene` reads: the 43 `f32` of `SCENE` (SPEC-D.5.3).
    pub const SCENE_ARG_BYTES: u32 = 172;
    /// Bytes `dl_mesh` reads (SPEC-D.5.4).
    pub const MESH_ARG_BYTES: u32 = 72;
    /// Largest side of an image in a material (SPEC-D.5.4).
    pub const MAX_IMAGE_SIDE: u32 = 1024;
    /// Largest channel of a `MESH`'s `tint` and of a `SCENE`'s `sun`,
    /// `sky`, `ground` and `fog` (SPEC-D.5.4, SPEC-D.6.1); `clear`, `gloss`
    /// and `fog_most` are at most 1.
    pub const MAX_COLOUR: f32 = 2.0;
    /// Where a pixel's four samples are, in sixteenths of a pixel from its
    /// upper left corner (SPEC-D.7.2).
    pub const SAMPLES: [(u8, u8); 4] = [(6, 14), (14, 10), (2, 6), (10, 2)];
    /// The exponent of the highlight is the first plus the second times
    /// `gloss` (SPEC-D.7.4).
    pub const GLOSS_EXPONENT: (f32, f32) = (8.0, 120.0);
    /// The shadow map's side in texels (SPEC-D.7.5).
    pub const SHADOW_MAP_SIDE: u32 = 2048;
    /// A point is moved this times `shadow_r` / [`SHADOW_MAP_SIDE`] along
    /// its normal before it is looked up in the shadow map (SPEC-D.7.5).
    pub const SHADOW_OFFSET: f32 = 2.8;
    /// A texel shades a point that is more than `shadow_reach` divided by
    /// this behind it (SPEC-D.7.5).
    pub const SHADOW_MARGIN_DIVISOR: f32 = 1000.0;
    /// The side of the square of texels a point's shadow is the share of
    /// (SPEC-D.7.5): 3 × 3.
    pub const SHADOW_TAPS: u32 = 3;

    /// `flags` bit 1 of `dl_glass` and `GLASS`: its light is added to what
    /// is behind it (SPEC-H.2.5, SPEC-H.3.2). Bit 0 is [`UNLIT`] and bit 2
    /// [`RECEIVES`], as for a `MESH`; a `GLASS` casts no shadow.
    pub const ADDITIVE: i32 = 2;
    /// Every bit of a `GLASS`'s `flags` that means something; any other bit
    /// set is `E_ARG` (SPEC-H.2.4).
    pub const GLASS_KNOWN: i32 = UNLIT | ADDITIVE | RECEIVES;
    /// Most `LIGHT` in a list (SPEC-H.2.1).
    pub const MAX_LIGHTS: u32 = 16;
    /// Bytes `dl_look` reads: the four `f32` of `LOOK` (SPEC-H.2.2).
    pub const LOOK_ARG_BYTES: u32 = 16;
    /// Bytes `dl_light` reads: the seven `f32` of `LIGHT` (SPEC-H.2.3).
    pub const LIGHT_ARG_BYTES: u32 = 28;
    /// Bytes `dl_glass` reads (SPEC-H.2.4).
    pub const GLASS_ARG_BYTES: u32 = 76;
    /// What `dl_glass` reads at `ptr`, little-endian (SPEC-H.2.4): as the
    /// fields of `GLASS` after the model, but `image` and `flags` are `i32`.
    pub const GLASS_ARG_FIELDS: &str =
        "m[12]: f32; image: i32; tint[3], gloss, opacity: f32; flags: i32";
    /// Largest channel of a `LIGHT`'s `color` and of a `GLASS`'s `tint`
    /// (SPEC-H.2.3, SPEC-H.2.4): light that is brighter than white, for
    /// the glow (SPEC-H.3.4).
    pub const MAX_LIGHT_COLOUR: f32 = 64.0;
    /// Least `reach` of a `LIGHT`, 2^-20 (SPEC-H.2.3).
    pub const MIN_REACH: f32 = 1.0 / 1_048_576.0;
    /// Least and largest `exposure` of a `LOOK` (SPEC-H.2.2).
    pub const EXPOSURE: (f32, f32) = (1.0 / 1_048_576.0, 64.0);
    /// Largest `bloom_from` of a `LOOK` (SPEC-H.2.2).
    pub const MAX_BLOOM_FROM: f32 = 64.0;
    /// Largest `haze` of a `LOOK` (SPEC-H.2.2).
    pub const MAX_HAZE: f32 = 4.0;
    /// The smaller sizes the glow is made of (SPEC-H.3.4).
    pub const BLOOM_LEVELS: u32 = 5;
    /// The weights of the glow's blur, over 16 (SPEC-H.3.4).
    pub const BLOOM_TAPS: [u32; 5] = [1, 4, 6, 4, 1];

    /// Bytes `dl_shade` reads: `ao_radius`, `ao_strength: f32`, `soft`,
    /// `sharp: i32`, `shafts: f32` (SPEC-I.2.2).
    pub const SHADE_ARG_BYTES: u32 = 20;
    /// What `dl_shade` reads at `ptr`, little-endian (SPEC-I.2.2).
    pub const SHADE_ARG_FIELDS: &str = "ao_radius, ao_strength: f32; soft, sharp: i32; shafts: f32";
    /// Bytes `dl_grade` reads: the five `f32` of `GRADE` (SPEC-I.2.3).
    pub const GRADE_ARG_BYTES: u32 = 20;
    /// Bytes `dl_relief` reads: `image: i32`, `depth: f32` (SPEC-I.2.4).
    pub const RELIEF_ARG_BYTES: u32 = 8;
    /// Bytes `dl_toon` reads: `bands: i32`, then eleven `f32` (SPEC-L.6.2).
    pub const TOON_ARG_BYTES: u32 = 48;
    /// What `dl_toon` reads at `ptr`, little-endian (SPEC-L.6.2).
    pub const TOON_ARG_FIELDS: &str =
        "bands: i32; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32";
    /// Bytes of a `TOON` with its opcode (SPEC-L.6.3).
    pub const TOON_BYTES: u32 = 46;
    /// Most tones of a `TOON` (SPEC-L.6.2); 0 leaves the light as it is.
    pub const MAX_BANDS: i32 = 4;
    /// `soft`, a `shadow` channel, `flat`, `ink`, an `ink_rgb` channel,
    /// `edge` and `crease` of a `TOON`: least and largest of each
    /// (SPEC-L.6.2).
    pub const TOON_RANGES: [(f32, f32); 7] = [
        (0.0, 0.25),
        (0.0, 2.0),
        (0.0, 1.0),
        (0.0, 4.0),
        (0.0, 1.0),
        (0.001, 1.0),
        (0.0, 180.0),
    ];
    /// Bytes `dl_focus` reads: four `f32`, then `size: i32` (SPEC-L.8.2).
    pub const FOCUS_ARG_BYTES: u32 = 20;
    /// What `dl_focus` reads at `ptr`, little-endian (SPEC-L.8.2).
    pub const FOCUS_ARG_FIELDS: &str = "distance, sharp, range, blur: f32; size: i32";
    /// Bytes of a `FOCUS` with its opcode (SPEC-L.8.3).
    pub const FOCUS_BYTES: u32 = 18;
    /// `distance`, `sharp`, `range` and `blur` of a `FOCUS`: least and
    /// largest of each (SPEC-L.8.2).
    pub const FOCUS_RANGES: [(f32, f32); 4] = [
        (0.0, 1_000_000.0),
        (0.0, 1_000_000.0),
        (0.001, 1_000_000.0),
        (0.0, 1.0),
    ];
    /// Least and largest `size` of a `FOCUS`: the size of the glow's
    /// pyramid the soft part is made at (SPEC-L.8.2, SPEC-L.9.2).
    pub const FOCUS_SIZES: (i32, i32) = (1, 4);
    /// Bytes `dl_rim` reads: `image: i32`, `strength`, `width: f32`
    /// (SPEC-L.10.2).
    pub const RIM_ARG_BYTES: u32 = 12;
    /// What `dl_rim` reads at `ptr`, little-endian (SPEC-L.10.2).
    pub const RIM_ARG_FIELDS: &str = "image: i32; strength, width: f32";
    /// Bytes of a `RIM` with its opcode (SPEC-L.10.3).
    pub const RIM_BYTES: u32 = 11;
    /// `strength` and `width` of a `RIM`: least and largest of each
    /// (SPEC-L.10.2).
    pub const RIM_RANGES: [(f32, f32); 2] = [(0.0, 16.0), (0.01, 1.0)];
    /// Most `RIM` in a list (SPEC-L.10.1).
    pub const MAX_RIMS: u32 = 64;
    /// Bytes `dl_air` reads: `base`, `falloff: f32` (SPEC-L.12.2).
    pub const AIR_ARG_BYTES: u32 = 8;
    /// What `dl_air` reads at `ptr`, little-endian (SPEC-L.12.2).
    pub const AIR_ARG_FIELDS: &str = "base, falloff: f32";
    /// Bytes of an `AIR` with its opcode (SPEC-L.12.3).
    pub const AIR_BYTES: u32 = 9;
    /// `base` and `falloff` of an `AIR`: least and largest of each
    /// (SPEC-L.12.2).
    pub const AIR_RANGES: [(f32, f32); 2] = [(-1_048_576.0, 1_048_576.0), (0.001, 1_048_576.0)];
    /// Bytes `dl_water` reads: `m[12]`, `colour[3]`, `time` and four waves
    /// of four `f32` (SPEC-L.14.2).
    pub const WATER_ARG_BYTES: u32 = 128;
    /// What `dl_water` reads at `ptr`, little-endian (SPEC-L.14.2).
    pub const WATER_ARG_FIELDS: &str =
        "m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32";
    /// Bytes of a `WATER` with its opcode (SPEC-L.14.3).
    pub const WATER_BYTES: u32 = 133;
    /// Most `WATER` in a list (SPEC-L.14.1).
    pub const MAX_WATERS: u32 = 16;
    /// A wave's `angle`, `length`, `height` and `speed`: least and largest
    /// of each (SPEC-L.14.2).
    pub const WAVE_RANGES: [(f32, f32); 4] = [
        (-1000.0, 1000.0),
        (0.01, 100_000.0),
        (0.0, 1000.0),
        (-100_000.0, 100_000.0),
    ];
    /// Largest channel of a `WATER`'s `colour` (SPEC-L.14.2).
    pub const MAX_WATER_COLOUR: f32 = 4.0;
    /// What a pixel of a `WATER`'s polygons costs besides a `MESH`'s, for
    /// its waves (SPEC-9.3.3).
    pub const WAVE_UNITS_PER_PIXEL: u64 = 4;
    /// Bytes `dl_matter` reads: `image`, `map: i32`, `glow: f32`
    /// (SPEC-L.18.2).
    pub const MATTER_ARG_BYTES: u32 = 12;
    /// What `dl_matter` reads at `ptr`, little-endian (SPEC-L.18.2).
    pub const MATTER_ARG_FIELDS: &str = "image, map: i32; glow: f32";
    /// Bytes of a `MATTER` with its opcode (SPEC-L.18.3).
    pub const MATTER_BYTES: u32 = 9;
    /// Most `MATTER` in a list (SPEC-L.18.1).
    pub const MAX_MATTERS: u32 = 64;
    /// Largest `glow` of a `MATTER` (SPEC-L.18.2).
    pub const MAX_GLOW: f32 = 64.0;
    /// Bytes of a `CUT` with its opcode (SPEC-L.20.3).
    pub const CUT_BYTES: u32 = 7;
    /// Most `CUT` in a list (SPEC-L.20.1).
    pub const MAX_CUTS: u32 = 64;
    /// The range of a `CUT`'s `edge`, both ends in it (SPEC-L.20.2).
    pub const CUT_EDGE: (f32, f32) = (0.01, 1.0);
    /// Bytes of a `MIRROR` with its opcode (SPEC-L.22.3).
    pub const MIRROR_BYTES: u32 = 9;
    /// Largest magnitude of a `MIRROR`'s `height` (SPEC-L.22.2).
    pub const MAX_MIRROR_HEIGHT: f32 = 1_048_576.0;
    /// Largest `ripple` of a `MIRROR` (SPEC-L.22.2).
    pub const MAX_RIPPLE: f32 = 64.0;
    /// Bytes of a `FAR` with its opcode (SPEC-L.24.3).
    pub const FAR_BYTES: u32 = 21;
    /// Bytes of a `SHEER` with its opcode (SPEC-L.26.3).
    pub const SHEER_BYTES: u32 = 7;
    /// Most `SHEER` in a list (SPEC-L.26.1).
    pub const MAX_SHEERS: u32 = 64;
    /// Largest `amount` of a `SHEER` (SPEC-L.26.2).
    pub const MAX_SHEER: f32 = 4.0;
    /// Bytes of a `WIND` with its opcode (SPEC-L.28.3).
    pub const WIND_BYTES: u32 = 15;
    /// Most `WIND` in a list (SPEC-L.28.1).
    pub const MAX_WINDS: u32 = 64;
    /// Largest magnitude of a `WIND`'s `x` and `z` (SPEC-L.28.2).
    pub const MAX_WIND: f32 = 1.0;
    /// Largest `phase` of a `WIND`: 2π rounded to the nearest f32
    /// (SPEC-L.28.2).
    pub const MAX_PHASE: f32 = core::f32::consts::TAU;
    /// Bytes of a `CLOUDS` with its opcode (SPEC-L.30.3).
    pub const CLOUDS_BYTES: u32 = 19;
    /// Smallest and largest `scale` of a `CLOUDS` (SPEC-L.30.2).
    pub const CLOUD_SCALE: (f32, f32) = (0.01, 1_048_576.0);
    /// Most instances of a `MANY` (SPEC-L.16.2).
    pub const MAX_INSTANCES: u32 = 4096;
    /// Most instances of a list's `MANY` together (SPEC-L.16.1).
    pub const MAX_LIST_INSTANCES: u32 = 65_536;
    /// Bytes of an instance, in what `dl_many` reads and in a `MANY`:
    /// `m[12]` and `tint[3]` (SPEC-L.16.2, SPEC-L.16.3).
    pub const INSTANCE_BYTES: u32 = 60;
    /// Bit 3 of a `MANY`'s `flags`: what it draws has no lines of its own
    /// under a `TOON` (SPEC-L.17.2). Bits 0 to 2 are as a `MESH`'s.
    pub const UNLINED: i32 = 8;
    /// Every bit of a `MANY`'s `flags` that means something (SPEC-L.16.2).
    pub const MANY_KNOWN: i32 = KNOWN | UNLINED;
    /// What `dl_many` reads at `ptr`, little-endian (SPEC-L.16.2).
    pub const MANY_ARG_FIELDS: &str =
        "image: i32; gloss: f32; flags: i32; count × (m[12]: f32; tint[3]: f32)";
    /// Bytes `dl_many` reads for `count` instances (SPEC-L.16.2).
    pub const fn many_arg_bytes(count: u32) -> u32 {
        12 + INSTANCE_BYTES * count
    }
    /// Bytes of a `MANY` of `count` instances with its opcode (SPEC-L.16.3).
    pub const fn many_bytes(count: u32) -> u32 {
        14 + INSTANCE_BYTES * count
    }
    /// What `dl_relief` reads at `ptr`, little-endian (SPEC-I.2.4).
    pub const RELIEF_ARG_FIELDS: &str = "image: i32; depth: f32";
    /// Least and largest `ao_radius` of a `SHADE`, in the world's units
    /// (SPEC-I.2.2).
    pub const AO_RADIUS: (f32, f32) = (1.0 / 1_048_576.0, 16.0);
    /// Largest `soft` of a `SHADE` (SPEC-I.2.2): the shadow is read from
    /// up to 9 × 9 texels (SPEC-I.3.4).
    pub const MAX_SOFT: i32 = 4;
    /// Largest `sharp` of a `SHADE` (SPEC-I.2.2): an image is read at up
    /// to 16 points (SPEC-I.3.5).
    pub const MAX_SHARP: i32 = 16;
    /// Largest `shafts` of a `SHADE` (SPEC-I.2.2).
    pub const MAX_SHAFTS: f32 = 4.0;
    /// `saturation`, `contrast`, `warmth`, `vignette` and `sharpen` of a
    /// `GRADE`: least and largest of each (SPEC-I.2.3).
    pub const GRADE_RANGES: [(f32, f32); 5] =
        [(0.0, 2.0), (0.5, 2.0), (-1.0, 1.0), (0.0, 1.0), (0.0, 1.0)];
    /// Least and largest `depth` of a `RELIEF`, in the world's units
    /// (SPEC-I.2.4).
    pub const RELIEF_DEPTH: (f32, f32) = (1.0 / 1_048_576.0, 1.0);
    /// Most `RELIEF` in a list (SPEC-I.2.1).
    pub const MAX_RELIEFS: u32 = 64;
    /// The points round a pixel that its shadow in corners is taken from
    /// (SPEC-I.3.2).
    pub const AO_POINTS: u32 = 16;
    /// The order of the turns of those points over 4 × 4 pixels, by
    /// `4 · (y mod 4) + (x mod 4)` (SPEC-I.3.2).
    pub const AO_TURNS: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    /// Steps the sun's shafts take towards the sun (SPEC-I.3.7).
    pub const SHAFT_STEPS: u32 = 32;

    /// Bytes of a skinned model's header: `n`, `k`, `j: u32`
    /// (SPEC-L.2.1).
    pub const SKIN_HEADER_BYTES: u32 = 12;
    /// Bytes of a skinned model's vertex: a model's 36 (SPEC-D.5.1), four
    /// joints and four weights (`u8`) (SPEC-L.2.1).
    pub const SKIN_VERTEX_BYTES: u32 = 44;
    /// The fields of a vertex of a skinned model, in order (SPEC-L.2.1).
    pub const SKIN_VERTEX_FIELDS: &str =
        "x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8; a0, a1, a2, a3: u8; b0, b1, b2, b3: u8";
    /// Largest `len` of `m3_skin`: a call over it copies nothing
    /// (SPEC-L.2.1).
    pub const MAX_SKIN_BYTES: u32 =
        SKIN_HEADER_BYTES + SKIN_VERTEX_BYTES * MAX_VERTICES + 2 * MAX_INDICES;
    /// Most joints of a skinned model, and of a `BEND` (SPEC-L.2.1,
    /// SPEC-L.2.2): a vertex names its joints with a byte.
    pub const MAX_JOINTS: u32 = 256;
    /// What a vertex's four weights sum to (SPEC-L.2.1): a weight `b` is
    /// `b / 255`.
    pub const WEIGHT_SUM: u32 = 255;
    /// Bytes of a joint matrix in `dl_bend` and `BEND`: 3 x 4 `f32`
    /// (SPEC-L.2.2, SPEC-L.2.4).
    pub const JOINT_BYTES: u32 = 48;
    /// Most `BEND` in a list (SPEC-L.2.3).
    pub const MAX_BENDS: u32 = 1024;
    /// Most joints of a list's `BEND` together (SPEC-L.2.3).
    pub const MAX_LIST_JOINTS: u32 = 65_536;
    /// What `dl_bend` reads at `ptr`, little-endian (SPEC-L.2.2): what
    /// `dl_mesh` reads, then `joints` joint matrices.
    pub const BEND_ARG_FIELDS: &str =
        "m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32; joints × J[12]: f32";
    /// Bytes `dl_bend` reads for `joints` joints (SPEC-L.2.2).
    pub const fn bend_arg_bytes(joints: u32) -> u32 {
        MESH_ARG_BYTES + JOINT_BYTES * joints
    }
    /// Bytes of a `BEND` with `joints` joints, its opcode with them
    /// (SPEC-L.2.4).
    pub const fn bend_bytes(joints: u32) -> u32 {
        74 + JOINT_BYTES * joints
    }

    /// Bytes of what `dl_sparks` reads before its sparks: `image: i32`,
    /// `tint[3]: f32`, `cells: i32`, `flags: i32` (SPEC-L.4.1).
    pub const SPARKS_HEADER_BYTES: u32 = 24;
    /// Bytes of a spark in `dl_sparks` and `SPARKS` (SPEC-L.4.1).
    pub const SPARK_BYTES: u32 = 24;
    /// The fields of a spark, in order (SPEC-L.4.1).
    pub const SPARK_FIELDS: &str = "x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16";
    /// Most sparks of a `SPARKS` (SPEC-L.4.1).
    pub const MAX_SPARKS: u32 = 16_384;
    /// Most sparks of a list's `SPARKS` together (SPEC-L.4.3).
    pub const MAX_LIST_SPARKS: u32 = 65_536;
    /// Most cells along a side of a `SPARKS`'s image (SPEC-L.4.1).
    pub const MAX_CELLS: u32 = 16;
    /// The flags a `SPARKS` or `TRAIL` may have: `ADDITIVE`, as a `GLASS`
    /// (SPEC-L.4.4).
    pub const SPARKS_KNOWN: i32 = ADDITIVE;
    /// What `dl_sparks` reads at `ptr`, little-endian (SPEC-L.4.1).
    pub const SPARKS_ARG_FIELDS: &str =
        "image: i32; tint[3]: f32; cells: i32; flags: i32; count × spark";
    /// Bytes `dl_sparks` reads for `count` sparks (SPEC-L.4.1).
    pub const fn sparks_arg_bytes(count: u32) -> u32 {
        SPARKS_HEADER_BYTES + SPARK_BYTES * count
    }
    /// Bytes of a `SPARKS` of `count` sparks, its opcode with them
    /// (SPEC-L.4.4).
    pub const fn sparks_bytes(count: u32) -> u32 {
        19 + SPARK_BYTES * count
    }
    /// Bytes of what `dl_trail` reads before its points: `image: i32`,
    /// `tint[3]: f32`, `flags: i32` (SPEC-L.4.2).
    pub const TRAIL_HEADER_BYTES: u32 = 20;
    /// Bytes of a point in `dl_trail` and `TRAIL` (SPEC-L.4.2).
    pub const TRAIL_POINT_BYTES: u32 = 20;
    /// The fields of a point of a trail, in order (SPEC-L.4.2).
    pub const TRAIL_POINT_FIELDS: &str = "x, y, z, width: f32; r, g, b, a: u8";
    /// Least and most points of a `TRAIL` (SPEC-L.4.2).
    pub const TRAIL_POINTS: (u32, u32) = (2, 256);
    /// What `dl_trail` reads at `ptr`, little-endian (SPEC-L.4.2).
    pub const TRAIL_ARG_FIELDS: &str = "image: i32; tint[3]: f32; flags: i32; count × point";
    /// Bytes `dl_trail` reads for `count` points (SPEC-L.4.2).
    pub const fn trail_arg_bytes(count: u32) -> u32 {
        TRAIL_HEADER_BYTES + TRAIL_POINT_BYTES * count
    }
    /// Bytes of a `TRAIL` of `count` points, its opcode with them
    /// (SPEC-L.4.4).
    pub const fn trail_bytes(count: u32) -> u32 {
        18 + TRAIL_POINT_BYTES * count
    }
}

/// Capability ids as delivered in `KIND_CAPABILITY` events (SPEC-A.4.1,
/// SPEC-A.2.1), in the order of SPEC-8.2.1.
pub mod cap {
    /// `net` {origins}.
    pub const NET: i32 = 1;
    /// `storage` {quota_kb}.
    pub const STORAGE: i32 = 2;
    /// `clipboard`.
    pub const CLIPBOARD: i32 = 3;
    /// `hires_time`.
    pub const HIRES_TIME: i32 = 4;
    /// `ime`.
    pub const IME: i32 = 5;
    /// `persist_frame`.
    pub const PERSIST_FRAME: i32 = 6;
    /// Highest valid capability id.
    pub const MAX: i32 = 6;

    /// Canonical names in id order (SPEC-8.2.1).
    pub const NAMES: [&str; 6] = [
        "net",
        "storage",
        "clipboard",
        "hires_time",
        "ime",
        "persist_frame",
    ];

    /// Canonical name of a capability id, or `None` outside 1..=6.
    pub fn name(id: i32) -> Option<&'static str> {
        if (1..=MAX).contains(&id) {
            Some(NAMES[(id - 1) as usize])
        } else {
            None
        }
    }

    /// Id of a capability name, or `None` for an unknown name.
    pub fn id(name: &str) -> Option<i32> {
        NAMES.iter().position(|n| *n == name).map(|i| i as i32 + 1)
    }

    /// `identity` (SPEC-G.2.1): the page may ask the client to assert who
    /// the user is. Since ABI 1.4; ids 1 to 6 are those of 1.0 and never
    /// change (SPEC-A.4.1).
    pub const IDENTITY: i32 = 7;

    /// The capabilities ABI 1.4 adds: id and canonical name.
    pub const ADDED_1_4: [(i32, &str); 1] = [(IDENTITY, "identity")];

    /// `messaging` (SPEC-J.2.1): the page may ask the client to seal and
    /// open letters in the user's name, with keys that stay in the
    /// client. Since ABI 1.7.
    pub const MESSAGING: i32 = 8;

    /// The capabilities ABI 1.7 adds: id and canonical name.
    pub const ADDED_1_7: [(i32, &str); 1] = [(MESSAGING, "messaging")];

    /// The capabilities of later minor versions, each with its version.
    fn added() -> impl Iterator<Item = (i32, &'static str, u32)> {
        ADDED_1_4
            .iter()
            .map(|c| (c.0, c.1, 4))
            .chain(ADDED_1_7.iter().map(|c| (c.0, c.1, 7)))
    }

    /// Canonical name of a capability id of any minor version.
    pub fn name_any(id: i32) -> Option<&'static str> {
        name(id).or_else(|| added().find(|c| c.0 == id).map(|c| c.1))
    }

    /// Id of a capability name of any minor version.
    pub fn id_any(name: &str) -> Option<i32> {
        id(name).or_else(|| added().find(|c| c.1 == name).map(|c| c.0))
    }

    /// The minor version that added the capability `name`: 0 for those
    /// of 1.0. A manifest of an older minor version may not ask for it
    /// (SPEC-8.2.5, SPEC-8.2.6).
    pub fn since(name: &str) -> Option<u32> {
        if id(name).is_some() {
            Some(0)
        } else {
            added().find(|c| c.1 == name).map(|c| c.2)
        }
    }
}

/// Pointer buttons (SPEC-A.2.2): the `c` argument of `POINTER_DOWN` and
/// `POINTER_UP` names one button; the `c` argument of `POINTER_MOVE` is a
/// mask with bit `n - 1` set for every held button `n`.
pub mod button {
    /// Left button, or the only one on a touch or pen device.
    pub const PRIMARY: i32 = 1;
    /// Right button.
    pub const SECONDARY: i32 = 2;
    /// Middle button or wheel press.
    pub const MIDDLE: i32 = 3;
    /// Back (the fourth button).
    pub const BACK: i32 = 4;
    /// Forward (the fifth button).
    pub const FORWARD: i32 = 5;
    /// Highest button number in 1.0.
    pub const MAX: i32 = 5;

    /// Names in button order, as the spec writes them.
    pub const NAMES: [&str; 5] = ["primär", "sekundär", "mitten", "bakåt", "framåt"];

    /// The bit of `POINTER_MOVE.c` that says `button` is held:
    /// `1 << (button - 1)`, or 0 for a number 1.0 does not define.
    pub const fn mask(button: i32) -> i32 {
        if button >= PRIMARY && button <= MAX {
            1 << (button - 1)
        } else {
            0
        }
    }

    /// Name of a button, or `None` outside 1..=5.
    pub fn name(button: i32) -> Option<&'static str> {
        if (PRIMARY..=MAX).contains(&button) {
            Some(NAMES[(button - 1) as usize])
        } else {
            None
        }
    }
}

/// Modifier bits in the `modifierare` argument of pointer, scroll and key
/// events (SPEC-A.5.1, SPEC-A.2.1).
pub mod modifier {
    /// Either Shift key.
    pub const SHIFT: i32 = 1;
    /// Either Control key.
    pub const CTRL: i32 = 2;
    /// Either Alt/Option key.
    pub const ALT: i32 = 4;
    /// Command (macOS) or Windows key.
    pub const META: i32 = 8;

    /// Every bit with its key, in bit order (SPEC-A.5.1).
    pub const ALL: [(i32, &str); 4] = [
        (SHIFT, "Skift"),
        (CTRL, "Ctrl"),
        (ALT, "Alt / Option"),
        (META, "Meta (Cmd / Win)"),
    ];
}

/// USB HID usage codes of the keys the host itself acts on (SPEC-10.3.1):
/// Tab moves focus and never reaches the module, backwards with Shift held
/// (modifier bit 1, SPEC-A.5.1); Enter and Escape are delivered as
/// `KEY_DOWN` for the module to act on. The Shift keys themselves arrive
/// as ordinary `KEY_DOWN`/`KEY_UP` with these codes.
pub mod key {
    /// Return / Enter (40).
    pub const ENTER: i32 = 0x28;
    /// Escape (41).
    pub const ESCAPE: i32 = 0x29;
    /// Tab (43); with Shift: backwards.
    pub const TAB: i32 = 0x2B;
    /// Left Shift (225).
    pub const SHIFT_LEFT: i32 = 0xE1;
    /// Right Shift (229).
    pub const SHIFT_RIGHT: i32 = 0xE5;
}

/// Semantic roles for `sem_node` (SPEC-A.3.1).
pub mod role {
    /// Plain text run.
    pub const TEXT: i32 = 1;
    /// Heading.
    pub const HEADING: i32 = 2;
    /// Link.
    pub const LINK: i32 = 3;
    /// Button.
    pub const BUTTON: i32 = 4;
    /// Text input.
    pub const TEXTBOX: i32 = 5;
    /// Checkbox.
    pub const CHECKBOX: i32 = 6;
    /// Radio button.
    pub const RADIO: i32 = 7;
    /// List container.
    pub const LIST: i32 = 8;
    /// List item.
    pub const LISTITEM: i32 = 9;
    /// Image with alt text.
    pub const IMAGE: i32 = 10;
    /// Table.
    pub const TABLE: i32 = 11;
    /// Table row.
    pub const ROW: i32 = 12;
    /// Table cell.
    pub const CELL: i32 = 13;
    /// Navigation region.
    pub const NAV: i32 = 14;
    /// Main content region.
    pub const MAIN: i32 = 15;
    /// Generic region.
    pub const REGION: i32 = 16;
    /// Dialog.
    pub const DIALOG: i32 = 17;
    /// Menu.
    pub const MENU: i32 = 18;
    /// Menu item.
    pub const MENUITEM: i32 = 19;
    /// Tab.
    pub const TAB: i32 = 20;
    /// Tab panel.
    pub const TABPANEL: i32 = 21;
    /// Progress indicator.
    pub const PROGRESS: i32 = 22;
    /// Slider.
    pub const SLIDER: i32 = 23;
    /// Separator.
    pub const SEPARATOR: i32 = 24;
    /// Highest valid role.
    pub const MAX: i32 = 24;

    /// Roles the host moves keyboard focus through, in document order
    /// (SPEC-10.3.2): the interactive widgets.
    pub const FOCUSABLE: [i32; 8] = [
        LINK, BUTTON, TEXTBOX, CHECKBOX, RADIO, MENUITEM, TAB, SLIDER,
    ];

    /// True when a node of this role takes focus (SPEC-10.3.2).
    pub fn is_focusable(role: i32) -> bool {
        FOCUSABLE.contains(&role)
    }

    /// Canonical lower-case name of a role, or `None` outside 1..=24 (SPEC-10.1.2).
    pub fn name(role: i32) -> Option<&'static str> {
        const NAMES: [&str; 24] = [
            "text",
            "heading",
            "link",
            "button",
            "textbox",
            "checkbox",
            "radio",
            "list",
            "listitem",
            "image",
            "table",
            "row",
            "cell",
            "nav",
            "main",
            "region",
            "dialog",
            "menu",
            "menuitem",
            "tab",
            "tabpanel",
            "progress",
            "slider",
            "separator",
        ];
        if (1..=MAX).contains(&role) {
            Some(NAMES[(role - 1) as usize])
        } else {
            None
        }
    }
}

/// Display list opcodes (SPEC appendix C, SPEC-C.1.1).
pub mod op {
    /// Rounded rectangle: x, y, w, h, radius: f32; color: u32.
    pub const RECT: u8 = 0x01;
    /// Text run: x, y, max_w: f32; style_id: u16; len: u16; utf8.
    pub const TEXT: u8 = 0x02;
    /// Image: x, y, w, h: f32; resource_id: u16; fit: u8.
    pub const IMAGE: u8 = 0x03;
    /// Path: color: u32; stroke_w: f32; n: u16; n commands.
    pub const PATH: u8 = 0x04;
    /// Push clip rectangle: x, y, w, h, radius: f32.
    pub const CLIP_PUSH: u8 = 0x05;
    /// Pop clip rectangle.
    pub const CLIP_POP: u8 = 0x06;
    // 0x07 (`LINE`) and 0x08 (`SHADOW`) were withdrawn before the freeze and
    // stay reserved: no import produced them (SPEC-C.1.1, SPEC-C.1.3).
    /// Part of an image, since ABI 1.1: x, y, w, h: f32; resource_id: u16;
    /// sx, sy, sw, sh: u16; flags: u8 (SPEC-D.3.1).
    pub const SPRITE: u8 = 0x09;
    /// The 3D layer's scene, since ABI 1.1: 43 `f32` (SPEC-D.6.1).
    pub const SCENE: u8 = 0x0A;
    /// A model drawn in the 3D layer, since ABI 1.1: model: u32;
    /// m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8 (SPEC-D.6.2).
    pub const MESH: u8 = 0x0B;
    /// The layer in linear light, since ABI 1.5: exposure, bloom,
    /// bloom_from, haze: f32 (SPEC-H.2.5).
    pub const LOOK: u8 = 0x0C;
    /// A point light in the 3D layer, since ABI 1.5: at[3], color[3],
    /// reach: f32 (SPEC-H.2.5).
    pub const LIGHT: u8 = 0x0D;
    /// A model drawn see-through or adding its light, since ABI 1.5:
    /// model: u32; m[12]: f32; image: u16; tint[3], gloss, opacity: f32;
    /// flags: u8 (SPEC-H.2.5).
    pub const GLASS: u8 = 0x0E;
    /// How light falls in the layer, since ABI 1.6: ao_radius,
    /// ao_strength: f32; soft, sharp: u8; shafts: f32 (SPEC-I.2.5).
    pub const SHADE: u8 = 0x0F;
    /// How the picture is finished, since ABI 1.6: saturation, contrast,
    /// warmth, vignette, sharpen: f32 (SPEC-I.2.5).
    pub const GRADE: u8 = 0x10;
    /// An image's height in its alpha, since ABI 1.6: image: u16;
    /// depth: f32 (SPEC-I.2.5).
    pub const RELIEF: u8 = 0x11;
    /// A sealed letter, drawn by the client from its own store, since ABI
    /// 1.8: x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8
    /// (SPEC-K.3.1).
    pub const LETTER: u8 = 0x12;
    /// The client's compose box, since ABI 1.8: x, y, w, h: f32; talk,
    /// node: u32; look: u8; color, max: u32 (SPEC-K.3.2).
    pub const COMPOSE: u8 = 0x13;
    /// The client's search box, since ABI 1.8: x, y, w, h: f32; node: u32;
    /// look: u8; color: u32 (SPEC-K.3.3).
    pub const FIND: u8 = 0x14;
    /// A model with a skin drawn bent by its joints, since ABI 1.9:
    /// model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8;
    /// joints: u16; joint[joints][12]: f32 (SPEC-L.2.4).
    pub const BEND: u8 = 0x15;
    /// Squares facing the eye, drawn as glass, since ABI 1.9 (SPEC-L.4.4).
    pub const SPARKS: u8 = 0x16;
    /// A band facing the eye, drawn as glass, since ABI 1.9 (SPEC-L.4.4).
    pub const TRAIL: u8 = 0x17;
    /// The layer drawn as a drawing, since ABI 1.9: bands: u8; soft: f32;
    /// shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32
    /// (SPEC-L.6.3).
    pub const TOON: u8 = 0x18;
    /// The layer sharp at a distance from the eye and soft before and
    /// behind it, since ABI 1.9: distance, sharp, range, blur: f32; size: u8
    /// (SPEC-L.8.3).
    pub const FOCUS: u8 = 0x19;
    /// A light edge where the surfaces of an image turn away from the eye
    /// with the sun behind them, since ABI 1.9: image: u16; strength,
    /// width: f32 (SPEC-L.10.3).
    pub const RIM: u8 = 0x1A;
    /// The fog and the haze thinned out with height, since ABI 1.9: base,
    /// falloff: f32 (SPEC-L.12.3).
    pub const AIR: u8 = 0x1B;
    /// A model drawn as water, since ABI 1.9: model: u32; m[12]: f32;
    /// colour[3]: f32; time: f32; wave[4]: angle, length, height, speed:
    /// f32 (SPEC-L.14.3).
    pub const WATER: u8 = 0x1C;
    /// A model drawn many times, since ABI 1.9: model: u32; image: u16;
    /// gloss: f32; flags: u8; count: u16; instance[count]: m[12], tint[3]:
    /// f32 (SPEC-L.16.3).
    pub const MANY: u8 = 0x1D;
    /// An image's map of where it shines and glows, since ABI 1.9: image,
    /// map: u16; glow: f32 (SPEC-L.18.3).
    pub const MATTER: u8 = 0x1E;
    /// An image's edge in its alpha, below which its surfaces are not
    /// there, since ABI 1.9: image: u16; edge: f32 (SPEC-L.20.3).
    pub const CUT: u8 = 0x1F;
    /// The water's plane and how far its waves move what it mirrors,
    /// since ABI 1.9: height, ripple: f32 (SPEC-L.22.3).
    pub const MIRROR: u8 = 0x20;
    /// A second shadow map, where the first does not reach, since ABI
    /// 1.9: x, y, z, radius, reach: f32 (SPEC-L.24.3).
    pub const FAR: u8 = 0x21;
    /// An image's translucency, the sun's light through its surfaces'
    /// backs, since ABI 1.9: image: u16; amount: f32 (SPEC-L.26.3).
    pub const SHEER: u8 = 0x22;
    /// The wind's sway of an image's vertices, since ABI 1.9: image: u16;
    /// x, z, phase: f32 (SPEC-L.28.3).
    pub const WIND: u8 = 0x23;
    /// The clouds' shadow, an image over the sun's light, since ABI 1.9:
    /// image: u16; scale, x, z, strength: f32 (SPEC-L.30.3).
    pub const CLOUDS: u8 = 0x24;
    /// Part of an image, filtered and tinted, since ABI 1.9: x, y, w, h:
    /// f32; resource_id, sx, sy, sw, sh: u16; tint: u32 (SPEC-L.34.3).
    pub const PICTURE: u8 = 0x25;
    /// End of list.
    pub const END: u8 = 0xFF;

    /// One opcode as appendix C lists it: code, name, fields and size.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Desc {
        /// The opcode byte.
        pub code: u8,
        /// Name as the spec writes it.
        pub name: &'static str,
        /// Fields after the opcode byte, in order, little-endian.
        pub fields: &'static str,
        /// Size in bytes including the opcode byte; `len` and `n` are the
        /// variable parts.
        pub bytes: &'static str,
    }

    /// Every opcode of 1.0 in numeric order (SPEC-C.1.1).
    pub const ALL: [Desc; 7] = [
        Desc {
            code: RECT,
            name: "RECT",
            fields: "x, y, w, h, radius: f32; color: u32",
            bytes: "25",
        },
        Desc {
            code: TEXT,
            name: "TEXT",
            fields: "x, y, max_w: f32; style_id: u16; len: u16; utf8[len]",
            bytes: "17 + len",
        },
        Desc {
            code: IMAGE,
            name: "IMAGE",
            fields: "x, y, w, h: f32; resource_id: u16; fit: u8",
            bytes: "20",
        },
        Desc {
            code: PATH,
            name: "PATH",
            fields: "color: u32; stroke_w: f32; n: u16; n × (u8 typ + 2 × f32)",
            bytes: "11 + 9n",
        },
        Desc {
            code: CLIP_PUSH,
            name: "CLIP_PUSH",
            fields: "x, y, w, h, radius: f32",
            bytes: "21",
        },
        Desc {
            code: CLIP_POP,
            name: "CLIP_POP",
            fields: "-",
            bytes: "1",
        },
        Desc {
            code: END,
            name: "END",
            fields: "-",
            bytes: "1",
        },
    ];

    /// Opcode bytes that are reserved and never appear in a 1.x list.
    pub const RESERVED: [u8; 2] = [0x07, 0x08];

    /// The opcodes ABI 1.1 adds to [`ALL`] (SPEC-D.3.1, SPEC-D.6.1,
    /// SPEC-D.6.2).
    pub const ADDED_1_1: [Desc; 3] = [
        Desc {
            code: SPRITE,
            name: "SPRITE",
            fields: "x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; flags: u8",
            bytes: "28",
        },
        Desc {
            code: SCENE,
            name: "SCENE",
            fields: "view[12], focal, cx, cy, near, far, sun_dir[3], sun[3], sky[3], ground[3], \
                     fog[3], fog_start, fog_full, fog_most, shadow_c[3], shadow_r, shadow_reach, \
                     clear[3]: f32",
            bytes: "173",
        },
        Desc {
            code: MESH,
            name: "MESH",
            fields: "model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8",
            bytes: "72",
        },
    ];

    /// The opcodes ABI 1.5 adds (SPEC-H.2.5).
    pub const ADDED_1_5: [Desc; 3] = [
        Desc {
            code: LOOK,
            name: "LOOK",
            fields: "exposure, bloom, bloom_from, haze: f32",
            bytes: "17",
        },
        Desc {
            code: LIGHT,
            name: "LIGHT",
            fields: "at[3], color[3], reach: f32",
            bytes: "29",
        },
        Desc {
            code: GLASS,
            name: "GLASS",
            fields: "model: u32; m[12]: f32; image: u16; tint[3], gloss, opacity: f32; flags: u8",
            bytes: "76",
        },
    ];

    /// The opcodes ABI 1.6 adds (SPEC-I.2.5).
    pub const ADDED_1_6: [Desc; 3] = [
        Desc {
            code: SHADE,
            name: "SHADE",
            fields: "ao_radius, ao_strength: f32; soft, sharp: u8; shafts: f32",
            bytes: "15",
        },
        Desc {
            code: GRADE,
            name: "GRADE",
            fields: "saturation, contrast, warmth, vignette, sharpen: f32",
            bytes: "21",
        },
        Desc {
            code: RELIEF,
            name: "RELIEF",
            fields: "image: u16; depth: f32",
            bytes: "7",
        },
    ];

    /// The opcodes ABI 1.8 adds (SPEC-K.3.1 to SPEC-K.3.3).
    pub const ADDED_1_8: [Desc; 3] = [
        Desc {
            code: LETTER,
            name: "LETTER",
            fields: "x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8",
            bytes: "27",
        },
        Desc {
            code: COMPOSE,
            name: "COMPOSE",
            fields: "x, y, w, h: f32; talk: u32; node: u32; look: u8; color: u32; max: u32",
            bytes: "34",
        },
        Desc {
            code: FIND,
            name: "FIND",
            fields: "x, y, w, h: f32; node: u32; look: u8; color: u32",
            bytes: "26",
        },
    ];

    /// The opcodes ABI 1.9 adds (SPEC-L.2.4, SPEC-L.4.4, SPEC-L.6.3).
    pub const ADDED_1_9: [Desc; 17] = [
        Desc {
            code: BEND,
            name: "BEND",
            fields: "model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8; joints: u16; joint[joints][12]: f32",
            bytes: "74 + 48 · joints",
        },
        Desc {
            code: SPARKS,
            name: "SPARKS",
            fields: "image: u16; tint[3]: f32; cells, flags: u8; count: u16; spark[count]: x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16",
            bytes: "19 + 24 · count",
        },
        Desc {
            code: TRAIL,
            name: "TRAIL",
            fields: "image: u16; tint[3]: f32; flags: u8; count: u16; point[count]: x, y, z, width: f32; r, g, b, a: u8",
            bytes: "18 + 20 · count",
        },
        Desc {
            code: TOON,
            name: "TOON",
            fields: "bands: u8; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32",
            bytes: "46",
        },
        Desc {
            code: FOCUS,
            name: "FOCUS",
            fields: "distance, sharp, range, blur: f32; size: u8",
            bytes: "18",
        },
        Desc {
            code: RIM,
            name: "RIM",
            fields: "image: u16; strength, width: f32",
            bytes: "11",
        },
        Desc {
            code: AIR,
            name: "AIR",
            fields: "base, falloff: f32",
            bytes: "9",
        },
        Desc {
            code: WATER,
            name: "WATER",
            fields: "model: u32; m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32",
            bytes: "133",
        },
        Desc {
            code: MANY,
            name: "MANY",
            fields: "model: u32; image: u16; gloss: f32; flags: u8; count: u16; instance[count]: m[12], tint[3]: f32",
            bytes: "14 + 60 · count",
        },
        Desc {
            code: MATTER,
            name: "MATTER",
            fields: "image, map: u16; glow: f32",
            bytes: "9",
        },
        Desc {
            code: CUT,
            name: "CUT",
            fields: "image: u16; edge: f32",
            bytes: "7",
        },
        Desc {
            code: MIRROR,
            name: "MIRROR",
            fields: "height, ripple: f32",
            bytes: "9",
        },
        Desc {
            code: FAR,
            name: "FAR",
            fields: "x, y, z, radius, reach: f32",
            bytes: "21",
        },
        Desc {
            code: SHEER,
            name: "SHEER",
            fields: "image: u16; amount: f32",
            bytes: "7",
        },
        Desc {
            code: WIND,
            name: "WIND",
            fields: "image: u16; x: f32; z: f32; phase: f32",
            bytes: "15",
        },
        Desc {
            code: CLOUDS,
            name: "CLOUDS",
            fields: "image: u16; scale: f32; x: f32; z: f32; strength: f32",
            bytes: "19",
        },
        Desc {
            code: PICTURE,
            name: "PICTURE",
            fields: "x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; tint: u32",
            bytes: "31",
        },
    ];
}

/// Hard limits enforced by the host (SPEC-6.1.4, SPEC-6.1.6, SPEC-9.3.1).
///
/// The byte caps (`MAX_*_BYTES`) bound every copy the host makes out of module
/// memory on an import call. They are the host's own resource limits in the
/// sense of SPEC-9.3.1 ("resursgränser per flik verkställs av värden"): a call
/// whose `len` exceeds its cap returns `E_ARG`, is logged, and copies nothing,
/// so a module cannot make the host allocate more than it would for a
/// well-formed call. The per-frame caps bound what the host holds for one
/// frame. The numbers are normative since v0.2 (SPEC-9.3.2).
pub mod limits {
    /// Maximum opcodes per frame.
    pub const MAX_OPS_PER_FRAME: u32 = 65_536;
    /// Maximum clip stack depth.
    pub const MAX_CLIP_DEPTH: u32 = 32;
    /// Frame budget in milliseconds of logical time (SPEC-5.3.3).
    pub const FRAME_BUDGET_MS: u32 = 8;
    /// Maximum `memory_max` in wasm pages (SPEC-8.1.3).
    pub const MAX_MEMORY_PAGES: u32 = 4096;
    /// Largest width or height of an image resource in pixels (SPEC-6.5.1).
    pub const MAX_IMAGE_SIDE_PX: u32 = 8192;

    /// Largest `len` accepted by `log` (SPEC-5.2.1): 4 KB (SPEC-9.3.1).
    pub const MAX_LOG_BYTES: u32 = 4096;
    /// Largest text accepted by `dl_text`, `text_measure` and `text_caret`
    /// (SPEC-5.2.3, SPEC-5.2.5): 64 KB less one byte, so that every string the
    /// text imports accept also fits the `len: u16` field of a `TEXT` opcode
    /// (SPEC-C.1.1) (SPEC-9.3.1).
    pub const MAX_TEXT_BYTES: u32 = 65_535;
    /// Largest path buffer accepted by `dl_path` (SPEC-5.2.3): 65 535 commands
    /// of 9 bytes, the most the `n: u16` field of a `PATH` opcode can carry
    /// (SPEC-C.1.1, SPEC-C.1.2) (SPEC-9.3.1).
    pub const MAX_PATH_BYTES: u32 = 65_535 * 9;
    /// Largest text accepted by `sem_node` (SPEC-5.2.13): 4 KB (SPEC-9.3.1).
    pub const MAX_SEM_TEXT_BYTES: u32 = 4096;
    /// Largest URL accepted by `navigate`, `link_register` and `fetch_begin`
    /// (SPEC-5.2.7, SPEC-5.2.10): 2 KB (SPEC-9.3.1).
    pub const MAX_URL_BYTES: u32 = 2048;
    /// Largest request body accepted by `fetch_begin` (SPEC-5.2.7): 1 MB (SPEC-9.3.1).
    pub const MAX_FETCH_BODY_BYTES: u32 = 1 << 20;
    /// Largest response body the host buffers for `fetch_read` (SPEC-5.2.7):
    /// 64 MB; a longer one is `E_TOO_LARGE` in `FETCH_DONE`.
    pub const MAX_FETCH_RESPONSE_BYTES: u32 = 64 << 20;
    /// Most requests open at once per instance (SPEC-5.2.7, SPEC-9.3.1):
    /// the 65th `fetch_begin` is `E_RATE`.
    pub const MAX_OPEN_FETCHES: u32 = 64;
    /// Largest key accepted by `state_put`, `state_get` and `state_delete`
    /// (SPEC-5.2.9): 256 bytes (SPEC-9.3.1).
    pub const MAX_STATE_KEY_BYTES: u32 = 256;
    /// Largest value accepted by `state_put` (SPEC-5.2.9): 1 MB (SPEC-9.3.1).
    pub const MAX_STATE_VALUE_BYTES: u32 = 1 << 20;
    /// Largest text accepted by `clipboard_write` (SPEC-5.2.12): 1 MB (SPEC-9.3.1).
    pub const MAX_CLIPBOARD_BYTES: u32 = 1 << 20;
    /// Maximum semantic nodes per frame (SPEC-10.1.1); the 65 537th is
    /// `E_DL_FULL`, like the 65 537th opcode (SPEC-6.1.6) (SPEC-9.3.1).
    pub const MAX_SEM_NODES_PER_FRAME: u32 = 65_536;
    /// Maximum text bytes held by the display list and the semantic tree
    /// together for one frame: 16 MB; a `dl_text` or `sem_node` that would
    /// exceed it is `E_DL_FULL` (SPEC-9.3.1).
    pub const MAX_FRAME_TEXT_BYTES: u32 = 16 << 20;
    /// Maximum links registered per frame (SPEC-5.2.10, SPEC-9.3.2): the
    /// list is emptied by `dl_begin` and the 4 097th `link_register` is
    /// `E_DL_FULL`.
    pub const MAX_LINKS_PER_FRAME: u32 = 4096;
}

/// Wasm value types used in ABI signatures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    /// 32-bit integer.
    I32,
    /// 64-bit integer.
    I64,
    /// 32-bit float.
    F32,
}

/// A function signature in the ABI: name, parameters, result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sig {
    /// Function name as exported or imported.
    pub name: &'static str,
    /// Parameter types in order.
    pub params: &'static [Ty],
    /// Result type, if any.
    pub result: Option<Ty>,
    /// The parameters with the names SPEC §5 gives them, as one
    /// `name: type, ...` string; the same count and types as `params`.
    pub args: &'static str,
}

impl Ty {
    /// The wasm type's name.
    pub const fn name(self) -> &'static str {
        match self {
            Ty::I32 => "i32",
            Ty::I64 => "i64",
            Ty::F32 => "f32",
        }
    }
}

use Ty::{F32, I32, I64};

/// The six functions every module must export, and nothing else (SPEC-4.2.1, SPEC-5.1.1..5.1.6).
pub const EXPORTS: &[Sig] = &[
    Sig {
        name: "vy_init",
        params: &[I32, I32, I32, F32],
        result: Some(I32),
        args: "abi_minor: i32, width: i32, height: i32, scale: f32",
    },
    Sig {
        name: "vy_frame",
        params: &[I32],
        result: Some(I32),
        args: "dt_ms: i32",
    },
    Sig {
        name: "vy_event",
        params: &[I32, I32, I32, I32, I32],
        result: Some(I32),
        args: "kind: i32, a: i32, b: i32, c: i32, d: i32",
    },
    Sig {
        name: "vy_resize",
        params: &[I32, I32, F32],
        result: None,
        args: "width: i32, height: i32, scale: f32",
    },
    Sig {
        name: "vy_suspend",
        params: &[],
        result: Some(I32),
        args: "",
    },
    Sig {
        name: "vy_alloc",
        params: &[I32],
        result: Some(I32),
        args: "size: i32",
    },
];

/// The 32 imports of ABI 1.0 in namespace `vy` (SPEC-5.2.1..5.2.13): frozen,
/// and what `docs/ABI-1.0.md` lists. A later minor version adds a table of
/// its own ([`IMPORTS_1_1`]); [`imports`] gives them all.
pub const IMPORTS: &[Sig] = &[
    // lifecycle (SPEC-5.2.1)
    Sig {
        name: "abi_version",
        params: &[],
        result: Some(I32),
        args: "",
    },
    Sig {
        name: "log",
        params: &[I32, I32, I32],
        result: Some(I32),
        args: "level: i32, ptr: i32, len: i32",
    },
    Sig {
        name: "request_frame",
        params: &[],
        result: None,
        args: "",
    },
    Sig {
        name: "exit",
        params: &[I32],
        result: None,
        args: "code: i32",
    },
    // display list (SPEC-5.2.3)
    Sig {
        name: "dl_begin",
        params: &[],
        result: Some(I32),
        args: "",
    },
    Sig {
        name: "dl_end",
        params: &[],
        result: Some(I32),
        args: "",
    },
    Sig {
        name: "dl_rect",
        params: &[F32, F32, F32, F32, F32, I32],
        result: Some(I32),
        args: "x: f32, y: f32, w: f32, h: f32, radius: f32, color: i32",
    },
    Sig {
        name: "dl_text",
        params: &[F32, F32, F32, I32, I32, I32],
        result: Some(I64),
        args: "x: f32, y: f32, w: f32, style_id: i32, ptr: i32, len: i32",
    },
    Sig {
        name: "dl_image",
        params: &[F32, F32, F32, F32, I32, I32],
        result: Some(I32),
        args: "x: f32, y: f32, w: f32, h: f32, resource_id: i32, fit: i32",
    },
    Sig {
        name: "dl_path",
        params: &[I32, I32, I32, F32],
        result: Some(I32),
        args: "ptr: i32, len: i32, color: i32, stroke_w: f32",
    },
    Sig {
        name: "dl_clip_push",
        params: &[F32, F32, F32, F32, F32],
        result: Some(I32),
        args: "x: f32, y: f32, w: f32, h: f32, radius: f32",
    },
    Sig {
        name: "dl_clip_pop",
        params: &[],
        result: Some(I32),
        args: "",
    },
    // text (SPEC-5.2.5)
    Sig {
        name: "text_style",
        params: &[I32, F32, I32, I32],
        result: Some(I32),
        args: "font_resource_id: i32, size_px: f32, weight: i32, color: i32",
    },
    Sig {
        name: "text_measure",
        params: &[I32, F32, I32, I32],
        result: Some(I64),
        args: "style_id: i32, max_w: f32, ptr: i32, len: i32",
    },
    Sig {
        name: "text_caret",
        params: &[I32, I32, I32, I32],
        result: Some(I64),
        args: "style_id: i32, ptr: i32, len: i32, byte_offset: i32",
    },
    // input (SPEC-5.2.6); `pointer_get` was withdrawn before the freeze:
    // the pointer arrives through `POINTER_MOVE` only.
    Sig {
        name: "key_down",
        params: &[I32],
        result: Some(I32),
        args: "code: i32",
    },
    Sig {
        name: "ime_begin",
        params: &[F32, F32, F32, F32],
        result: Some(I32),
        args: "x: f32, y: f32, w: f32, h: f32",
    },
    Sig {
        name: "ime_end",
        params: &[],
        result: Some(I32),
        args: "",
    },
    // network (SPEC-5.2.7)
    Sig {
        name: "fetch_begin",
        params: &[I32, I32, I32, I32, I32],
        result: Some(I32),
        args: "method: i32, url_ptr: i32, url_len: i32, body_ptr: i32, body_len: i32",
    },
    Sig {
        name: "fetch_poll",
        params: &[I32],
        result: Some(I32),
        args: "req_id: i32",
    },
    Sig {
        name: "fetch_read",
        params: &[I32, I32, I32],
        result: Some(I32),
        args: "req_id: i32, dst_ptr: i32, max: i32",
    },
    Sig {
        name: "fetch_cancel",
        params: &[I32],
        result: Some(I32),
        args: "req_id: i32",
    },
    // storage (SPEC-5.2.9)
    Sig {
        name: "state_put",
        params: &[I32, I32, I32, I32],
        result: Some(I32),
        args: "key_ptr: i32, key_len: i32, val_ptr: i32, val_len: i32",
    },
    Sig {
        name: "state_get",
        params: &[I32, I32, I32, I32],
        result: Some(I32),
        args: "key_ptr: i32, key_len: i32, dst_ptr: i32, max: i32",
    },
    Sig {
        name: "state_delete",
        params: &[I32, I32],
        result: Some(I32),
        args: "key_ptr: i32, key_len: i32",
    },
    // navigation (SPEC-5.2.10)
    Sig {
        name: "navigate",
        params: &[I32, I32, I32],
        result: Some(I32),
        args: "url_ptr: i32, url_len: i32, replace: i32",
    },
    Sig {
        name: "link_register",
        params: &[I32, F32, F32, F32, F32, I32, I32],
        result: Some(I32),
        args: "id: i32, x: f32, y: f32, w: f32, h: f32, url_ptr: i32, url_len: i32",
    },
    // time and randomness (SPEC-5.2.11)
    Sig {
        name: "now_ms",
        params: &[],
        result: Some(I64),
        args: "",
    },
    Sig {
        name: "random",
        params: &[I32, I32],
        result: Some(I32),
        args: "dst_ptr: i32, len: i32",
    },
    // clipboard (SPEC-5.2.12)
    Sig {
        name: "clipboard_read",
        params: &[I32, I32],
        result: Some(I32),
        args: "dst_ptr: i32, max: i32",
    },
    Sig {
        name: "clipboard_write",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    // semantics (SPEC-5.2.13)
    Sig {
        name: "sem_node",
        params: &[I32, I32, I32, F32, F32, F32, F32, I32, I32],
        result: Some(I32),
        args:
            "id: i32, parent_id: i32, role: i32, x: f32, y: f32, w: f32, h: f32, ptr: i32, len: i32",
    },
];

/// The imports ABI 1.1 adds, numbered on from the 32 of 1.0: the first is
/// import 33 (SPEC-D.2.1).
pub const IMPORTS_1_1: &[Sig] = &[
    Sig {
        name: "dl_sprite",
        params: &[F32, F32, F32, F32, I32, I32, I32, I32, I32, I32],
        result: Some(I32),
        args: "x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32",
    },
    // the 3D layer (SPEC-D.5.1–D.5.4)
    Sig {
        name: "m3_model",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    Sig {
        name: "m3_drop",
        params: &[I32],
        result: Some(I32),
        args: "model: i32",
    },
    Sig {
        name: "dl_scene",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_mesh",
        params: &[I32, I32],
        result: Some(I32),
        args: "model: i32, ptr: i32",
    },
];

/// The imports ABI 1.2 adds, numbered on from the 37 of 1.1: the first is
/// import 38 (SPEC-E.2.1).
pub const IMPORTS_1_2: &[Sig] = &[Sig {
    name: "pointer_lock",
    params: &[I32],
    result: Some(I32),
    args: "on: i32",
}];

/// The imports ABI 1.3 adds, numbered on from the 38 of 1.2: sound
/// (SPEC-F.2.1), imports 39 to 41.
pub const IMPORTS_1_3: &[Sig] = &[
    Sig {
        name: "snd_sample",
        params: &[I32, I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32, rate: i32",
    },
    Sig {
        name: "snd_drop",
        params: &[I32],
        result: Some(I32),
        args: "sound: i32",
    },
    Sig {
        name: "snd_play",
        params: &[I32, I32, I32, I32],
        result: Some(I32),
        args: "sound: i32, left: i32, right: i32, pitch: i32",
    },
];

/// The limits of sound (SPEC appendix F.2).
pub mod snd {
    /// The most bytes of one sound (SPEC-F.2.2).
    pub const MAX_SOUND_BYTES: i32 = 4 << 20;
    /// The most bytes of an instance's living sounds together (SPEC-F.2.2).
    pub const MAX_TOTAL_BYTES: i32 = 16 << 20;
    /// The most living sounds of an instance (SPEC-F.2.2).
    pub const MAX_SOUNDS: i32 = 256;
    /// The fewest samples a second of a sound (SPEC-F.2.2).
    pub const MIN_RATE: i32 = 8_000;
    /// The most samples a second of a sound (SPEC-F.2.2).
    pub const MAX_RATE: i32 = 48_000;
    /// The strength of a play in a channel, in thousandths, at most
    /// (SPEC-F.2.4).
    pub const MAX_GAIN: i32 = 1_000;
    /// The lowest pitch of a play, in thousandths of the sound's own
    /// (SPEC-F.2.4).
    pub const MIN_PITCH: i32 = 250;
    /// The highest pitch of a play, in thousandths (SPEC-F.2.4).
    pub const MAX_PITCH: i32 = 4_000;
    /// The most plays a page gets between two of its frames (SPEC-F.2.4).
    pub const MAX_PLAYS_PER_FRAME: i32 = 64;
    /// The most plays of a page that sound at once (SPEC-F.2.6).
    pub const MAX_VOICES: i32 = 32;
}

/// The import ABI 1.4 adds, numbered on from the 41 of 1.3: import 42
/// (SPEC-G.2.2).
pub const IMPORTS_1_4: &[Sig] = &[Sig {
    name: "id_sign",
    params: &[I32, I32],
    result: Some(I32),
    args: "ptr: i32, len: i32",
}];

/// The imports ABI 1.5 adds, numbered on from the 42 of 1.4: imports 43
/// to 45 (SPEC-H.2.2 to SPEC-H.2.4).
pub const IMPORTS_1_5: &[Sig] = &[
    Sig {
        name: "dl_look",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_light",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_glass",
        params: &[I32, I32],
        result: Some(I32),
        args: "model: i32, ptr: i32",
    },
];

/// The imports ABI 1.6 adds, numbered on from the 45 of 1.5: imports 46
/// to 48 (SPEC-I.2.2 to SPEC-I.2.4).
pub const IMPORTS_1_6: &[Sig] = &[
    Sig {
        name: "dl_shade",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_grade",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_relief",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
];

/// The imports ABI 1.7 adds, numbered on from the 48 of 1.6: imports 49
/// to 51 (SPEC-J.2.2 to SPEC-J.2.4).
pub const IMPORTS_1_7: &[Sig] = &[
    Sig {
        name: "msg_device",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    Sig {
        name: "msg_seal",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    Sig {
        name: "msg_open",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
];

/// The imports ABI 1.8 adds, numbered on from the 51 of 1.7: imports 52
/// to 61 (SPEC-K.2.3 to SPEC-K.2.12).
pub const IMPORTS_1_8: &[Sig] = &[
    Sig {
        name: "msg_hold",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    Sig {
        name: "msg_measure",
        params: &[I32, F32, I32],
        result: Some(I32),
        args: "letter: i32, w: f32, look: i32",
    },
    Sig {
        name: "dl_letter",
        params: &[I32, F32, F32, F32, I32, I32, I32],
        result: Some(I32),
        args: "letter: i32, x: f32, y: f32, w: f32, look: i32, color: i32, flags: i32",
    },
    Sig {
        name: "sem_letter",
        params: &[I32, I32],
        result: Some(I32),
        args: "node_id: i32, letter: i32",
    },
    Sig {
        name: "msg_talk",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    Sig {
        name: "dl_compose",
        params: &[I32, I32, F32, F32, F32, F32, I32, I32, I32],
        result: Some(I32),
        args: "talk: i32, node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32, max: i32",
    },
    Sig {
        name: "dl_find",
        params: &[I32, F32, F32, F32, F32, I32, I32],
        result: Some(I32),
        args: "node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32",
    },
    Sig {
        name: "msg_forward",
        params: &[I32, I32],
        result: Some(I32),
        args: "letter: i32, talk: i32",
    },
    Sig {
        name: "msg_copy",
        params: &[I32],
        result: Some(I32),
        args: "letter: i32",
    },
    Sig {
        name: "msg_drop",
        params: &[I32],
        result: Some(I32),
        args: "handle: i32",
    },
];

/// The limits and values of sealed text (SPEC appendix K.2).
pub mod sealed {
    /// The sizes of the four fixed looks, in logical pixels, for `look`
    /// 0 to 3 (SPEC-K.2.4): the role `ui`, weight 400.
    pub const LOOK_SIZES: [f32; 4] = [14.0, 16.0, 20.0, 24.0];
    /// The weight of every fixed look.
    pub const LOOK_WEIGHT: i32 = 400;
    /// A measured width is a multiple of this many logical pixels.
    pub const WIDTH_STEP: i32 = 64;
    /// The narrowest width a letter is measured at.
    pub const MIN_WIDTH: f32 = 192.0;
    /// The widest.
    pub const MAX_WIDTH: f32 = 16_384.0;
    /// The pairs of width and look a letter is measured with, at most.
    pub const MAX_PAIRS: usize = 4;
    /// The letters an instance holds, at most (SPEC-K.2.2).
    pub const MAX_LETTERS: usize = 4096;
    /// The talks an instance holds, at most.
    pub const MAX_TALKS: usize = 64;
    /// The bytes of text an instance holds, at most: 16 MiB.
    pub const MAX_TEXT_BYTES: usize = 16 << 20;
    /// The most bytes of what `msg_talk` reads (SPEC-K.2.7), as `msg_seal`.
    pub const MAX_TALK: i32 = 40_960;
    /// The least side of a compose or find box (SPEC-K.2.8).
    pub const MIN_BOX: f32 = 16.0;
    /// `dl_letter`'s flag: the user may select in the letter (SPEC-K.4.3).
    pub const FLAG_SELECT: i32 = 1;
}

/// The limits and values of Brev (SPEC appendix J.2).
pub mod msg {
    /// `msg_device`'s first byte: publish the device for the relay
    /// (SPEC-J.2.2).
    pub const OP_PUBLISH: u8 = 1;
    /// `msg_device`'s first byte: prove the device to the relay.
    pub const OP_PROVE: u8 = 2;
    /// The most bytes of a relay's challenge (SPEC-J.2.2).
    pub const MAX_CHALLENGE: i32 = 1024;
    /// `msg_seal`'s first byte: to the device of a bundle (SPEC-J.2.3).
    pub const TO_BUNDLE: u8 = 1;
    /// `msg_seal`'s first byte: in a session the page has the id of.
    pub const TO_SESSION: u8 = 2;
    /// A letter's art, after the recipient in `msg_seal` and after the
    /// sender's device in `msg_open`'s answer (SPEC-J.2.3, SPEC-J.2.4,
    /// beslut 23): text, for the user to read.
    pub const ART_TEXT: u8 = 0;
    /// A letter's art: the page's own data.
    pub const ART_DATA: u8 = 1;
    /// The most bytes of a text (SPEC-J.2.3).
    pub const MAX_TEXT: i32 = 32_768;
    /// The most bytes of what `msg_seal` reads (SPEC-J.2.3).
    pub const MAX_SEAL: i32 = 40_960;
    /// The most bytes of an envelope (SPEC-J.2.4). What a client makes is
    /// its own measure (SPEC-J.2.9, SPEC-9.5.6), and no longer than this.
    pub const MAX_ENVELOPE: i32 = 40_960;
    /// The length of a session's id and of a device's.
    pub const ID_LEN: usize = 16;
    /// `msg_open`'s answer: an account the user has written to, with the
    /// same key and device as then.
    pub const KNOWN: u8 = 0;
    /// `msg_open`'s answer: an account the user has not written to: a
    /// request, from its first letter of any art until the user writes.
    pub const NEW: u8 = 1;
    /// `msg_open`'s answer: an account with another key or device than
    /// before, until the user writes to it again.
    pub const CHANGED: u8 = 2;
    /// The most requests of an instance that wait for their answer
    /// (SPEC-J.2.6).
    pub const MAX_PENDING: i32 = 16;
    /// The most requests of an instance in a minute (SPEC-J.2.6).
    pub const MAX_REQUESTS_PER_MINUTE: i32 = 600;
}

/// The imports ABI 1.9 adds, numbered on from the 61 of 1.8: imports 62
/// to 65 (SPEC-L.2.1, SPEC-L.2.2, SPEC-L.4.1, SPEC-L.4.2).
pub const IMPORTS_1_9: &[Sig] = &[
    Sig {
        name: "m3_skin",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, len: i32",
    },
    Sig {
        name: "dl_bend",
        params: &[I32, I32, I32],
        result: Some(I32),
        args: "model: i32, ptr: i32, joints: i32",
    },
    Sig {
        name: "dl_sparks",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, count: i32",
    },
    Sig {
        name: "dl_trail",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, count: i32",
    },
    Sig {
        name: "dl_toon",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_focus",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_rim",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_air",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_water",
        params: &[I32, I32],
        result: Some(I32),
        args: "model: i32, ptr: i32",
    },
    Sig {
        name: "dl_many",
        params: &[I32, I32, I32],
        result: Some(I32),
        args: "model: i32, ptr: i32, count: i32",
    },
    Sig {
        name: "dl_matter",
        params: &[I32],
        result: Some(I32),
        args: "ptr: i32",
    },
    Sig {
        name: "dl_cut",
        params: &[I32, F32],
        result: Some(I32),
        args: "image: i32, edge: f32",
    },
    Sig {
        name: "dl_mirror",
        params: &[F32, F32],
        result: Some(I32),
        args: "height: f32, ripple: f32",
    },
    Sig {
        name: "dl_far",
        params: &[F32, F32, F32, F32, F32],
        result: Some(I32),
        args: "x: f32, y: f32, z: f32, radius: f32, reach: f32",
    },
    Sig {
        name: "dl_sheer",
        params: &[I32, F32],
        result: Some(I32),
        args: "image: i32, amount: f32",
    },
    Sig {
        name: "dl_wind",
        params: &[I32, F32, F32, F32],
        result: Some(I32),
        args: "image: i32, x: f32, z: f32, phase: f32",
    },
    Sig {
        name: "dl_clouds",
        params: &[I32, F32, F32, F32, F32],
        result: Some(I32),
        args: "image: i32, scale: f32, x: f32, z: f32, strength: f32",
    },
    Sig {
        name: "res_read",
        params: &[I32, I32, I32, I32],
        result: Some(I32),
        args: "id: i32, at: i32, dst_ptr: i32, max: i32",
    },
    Sig {
        name: "dl_picture",
        params: &[F32, F32, F32, F32, I32, I32, I32, I32, I32, I32],
        result: Some(I32),
        args: "x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, tint: i32",
    },
];

/// The imports ABI 1.10 adds, numbered on from the 80 of 1.9: imports 81
/// to 83 (SPEC-M.2.1, SPEC-M.3.1, SPEC-M.4.1).
pub const IMPORTS_1_10: &[Sig] = &[
    Sig {
        name: "snd_open",
        params: &[I32],
        result: Some(I32),
        args: "id: i32",
    },
    Sig {
        name: "snd_scene",
        params: &[I32, I32],
        result: Some(I32),
        args: "ptr: i32, count: i32",
    },
    Sig {
        name: "res_ready",
        params: &[I32],
        result: Some(I32),
        args: "id: i32",
    },
];

/// The limits of identity (SPEC appendix G.2).
pub mod id {
    /// The most bytes of a server's challenge (SPEC-G.2.2).
    pub const MAX_CHALLENGE: i32 = 1024;
    /// The most requests a page gets an id for in a minute (SPEC-G.2.2).
    pub const MAX_REQUESTS_PER_MINUTE: i32 = 30;
    /// The first four bytes of an assertion of ABI 1.4 (SPEC-G.2.4).
    pub const ASSERTION_MAGIC: [u8; 4] = *b"VYA1";
}

/// Every import of this ABI in number order, each with the minor version
/// that added it.
pub fn imports() -> impl Iterator<Item = (&'static Sig, u32)> {
    IMPORTS
        .iter()
        .map(|s| (s, 0))
        .chain(IMPORTS_1_1.iter().map(|s| (s, 1)))
        .chain(IMPORTS_1_2.iter().map(|s| (s, 2)))
        .chain(IMPORTS_1_3.iter().map(|s| (s, 3)))
        .chain(IMPORTS_1_4.iter().map(|s| (s, 4)))
        .chain(IMPORTS_1_5.iter().map(|s| (s, 5)))
        .chain(IMPORTS_1_6.iter().map(|s| (s, 6)))
        .chain(IMPORTS_1_7.iter().map(|s| (s, 7)))
        .chain(IMPORTS_1_8.iter().map(|s| (s, 8)))
        .chain(IMPORTS_1_9.iter().map(|s| (s, 9)))
        .chain(IMPORTS_1_10.iter().map(|s| (s, 10)))
}

/// Look up an import signature by name, in any minor version.
pub fn import(name: &str) -> Option<&'static Sig> {
    imports().map(|(s, _)| s).find(|s| s.name == name)
}

/// The minor version that added import `name` (SPEC-4.3.4): a module
/// whose manifest declares an older one may not import it.
pub fn import_since(name: &str) -> Option<u32> {
    imports().find(|(s, _)| s.name == name).map(|(_, m)| m)
}

/// Look up an export signature by name.
pub fn export(name: &str) -> Option<&'static Sig> {
    EXPORTS.iter().find(|s| s.name == name)
}

#[cfg(test)]
mod tests {

    use super::*;

    /// SPEC-2.1.3: the host API has at most 40 imports in 1.0.
    #[test]
    fn spec_2_1_3_import_count_under_40() {
        assert!(IMPORTS.len() <= 40, "{} imports", IMPORTS.len());
    }

    /// SPEC-4.2.1, SPEC-5.1.1..SPEC-5.1.6: exactly six exports with the specified names.
    #[test]
    fn spec_4_2_1_exactly_six_exports() {
        let names: [&str; 6] = [
            "vy_init",
            "vy_frame",
            "vy_event",
            "vy_resize",
            "vy_suspend",
            "vy_alloc",
        ];
        assert_eq!(EXPORTS.len(), 6);
        for n in names {
            assert!(export(n).is_some(), "missing export {n}");
        }
    }

    /// SPEC-5.1.1: vy_init signature.
    #[test]
    fn spec_5_1_1_init_signature() {
        let s = export("vy_init").unwrap();
        assert_eq!(s.params, &[I32, I32, I32, F32]);
        assert_eq!(s.result, Some(I32));
    }

    /// SPEC-5.1.2: vy_frame signature.
    #[test]
    fn spec_5_1_2_frame_signature() {
        let s = export("vy_frame").unwrap();
        assert_eq!(s.params, &[I32]);
        assert_eq!(s.result, Some(I32));
    }

    /// SPEC-5.1.3: vy_event signature.
    #[test]
    fn spec_5_1_3_event_signature() {
        let s = export("vy_event").unwrap();
        assert_eq!(s.params, &[I32, I32, I32, I32, I32]);
        assert_eq!(s.result, Some(I32));
    }

    /// SPEC-5.1.4: vy_resize signature.
    #[test]
    fn spec_5_1_4_resize_signature() {
        let s = export("vy_resize").unwrap();
        assert_eq!(s.params, &[I32, I32, F32]);
        assert_eq!(s.result, None);
    }

    /// SPEC-5.1.5: vy_suspend signature.
    #[test]
    fn spec_5_1_5_suspend_signature() {
        let s = export("vy_suspend").unwrap();
        assert!(s.params.is_empty());
        assert_eq!(s.result, Some(I32));
    }

    /// SPEC-5.1.6: vy_alloc signature.
    #[test]
    fn spec_5_1_6_alloc_signature() {
        let s = export("vy_alloc").unwrap();
        assert_eq!(s.params, &[I32]);
        assert_eq!(s.result, Some(I32));
    }

    /// SPEC-5.2.1: abi_version encodes MAJOR*100+MINOR.
    #[test]
    fn spec_5_2_1_abi_version_encoding() {
        assert_eq!(ABI_VERSION, (ABI_MAJOR * 100 + ABI_MINOR) as i32);
        assert!(import("abi_version").is_some());
        assert!(import("log").is_some());
        assert!(import("request_frame").is_some());
        assert!(import("exit").is_some());
    }

    /// SPEC-5.2.1: `log.level` is 0 debug, 1 info, 2 warn, 3 error, and a
    /// host records any other value as 3.
    #[test]
    fn spec_5_2_1_log_levels() {
        assert_eq!(
            (level::DEBUG, level::INFO, level::WARN, level::ERROR),
            (0, 1, 2, 3)
        );
        assert_eq!(level::MAX, 3);
        assert_eq!(level::NAMES, ["debug", "info", "warn", "error"]);
        for l in 0..=3 {
            assert_eq!(level::clamp(l), l);
        }
        for bad in [-1, 4, 99, i32::MIN, i32::MAX] {
            assert_eq!(level::clamp(bad), level::ERROR, "{bad}");
            assert_eq!(level::name(bad), "error");
        }
        assert_eq!(level::name(level::WARN), "warn");
    }

    /// SPEC-5.2.7: `fetch_begin.method` is 0 GET, 1 POST, 2 PUT, 3 DELETE
    /// and nothing else.
    #[test]
    fn spec_5_2_7_fetch_methods() {
        assert_eq!(
            (method::GET, method::POST, method::PUT, method::DELETE),
            (0, 1, 2, 3)
        );
        assert_eq!(method::MAX, 3);
        assert_eq!(method::name(method::GET), Some("GET"));
        assert_eq!(method::name(method::DELETE), Some("DELETE"));
        assert_eq!(
            method::name(4),
            None,
            "HEAD, PATCH and the rest are not in 1.0"
        );
        assert_eq!(method::name(-1), None);
        assert_eq!(method::NAMES.len(), method::MAX as usize + 1);
    }

    /// SPEC-5.2.3, SPEC-5.2.5, SPEC-5.2.6, SPEC-5.2.7, SPEC-5.2.9, SPEC-5.2.10,
    /// SPEC-5.2.11, SPEC-5.2.12, SPEC-5.2.13: every import group is present with
    /// the stated arity.
    #[test]
    fn spec_5_2_import_groups_present() {
        let expect: &[(&str, usize)] = &[
            ("dl_rect", 6),
            ("dl_text", 6),
            ("dl_image", 6),
            ("dl_clip_push", 5),
            ("text_style", 4),
            ("key_down", 1),
            ("fetch_begin", 5),
            ("state_put", 4),
            ("navigate", 3),
            ("link_register", 7),
            ("now_ms", 0),
            ("random", 2),
            ("clipboard_read", 2),
            ("sem_node", 9),
        ];
        for (name, arity) in expect {
            let s = import(name).unwrap_or_else(|| panic!("missing import {name}"));
            assert_eq!(s.params.len(), *arity, "{name} arity");
        }
        assert!(
            import("pointer_get").is_none(),
            "withdrawn: the pointer is delivered by POINTER_MOVE only (SPEC-5.2.6)"
        );
        assert_eq!(IMPORTS.len(), 32);
        // No duplicate names (SPEC-2.1.1: one canonical expression per operation).
        for (i, a) in IMPORTS.iter().enumerate() {
            for b in &IMPORTS[i + 1..] {
                assert_ne!(a.name, b.name, "duplicate import");
            }
        }
    }

    /// SPEC-5.3.1, SPEC-5.3.2, SPEC-6.1.4, SPEC-A.1.1: every import that has
    /// an error path in appendix A returns a status (`i32`, or `i64` for the
    /// text measurements); only `request_frame` and `exit`, which cannot
    /// fail, return nothing.
    #[test]
    fn spec_5_3_1_fallible_imports_return_status() {
        for s in IMPORTS {
            match s.name {
                "request_frame" | "exit" => assert_eq!(s.result, None, "{}", s.name),
                "text_measure" | "text_caret" | "dl_text" | "now_ms" => {
                    assert_eq!(s.result, Some(I64), "{}", s.name)
                }
                _ => assert_eq!(s.result, Some(I32), "{} returns a status", s.name),
            }
        }
    }

    /// SPEC-A.1.1: error code values are fixed.
    #[test]
    fn spec_a_1_1_error_codes_fixed() {
        assert_eq!(err::OK, 0);
        assert_eq!(err::E_DENIED, -1);
        assert_eq!(err::E_DL_STATE, -10);
        assert_eq!(err::E_DL_FULL, -11);
        assert_eq!(err::E_DL_CLIP, -12);
        assert_eq!(err::E_ORIGIN, -30);
        assert_eq!(err::E_GESTURE, -40);
    }

    /// SPEC-5.2.3, SPEC-C.1.1: `dl_image` takes `fit` as its last argument and
    /// the three fit modes are 0 cover, 1 contain, 2 stretch.
    #[test]
    fn spec_5_2_3_image_fit_modes() {
        let s = import("dl_image").unwrap();
        assert_eq!(s.params, &[F32, F32, F32, F32, I32, I32]);
        assert_eq!(s.result, Some(I32));
        assert_eq!(fit::COVER, 0);
        assert_eq!(fit::CONTAIN, 1);
        assert_eq!(fit::STRETCH, 2);
        assert_eq!(fit::MAX, 2);
        assert_eq!(limits::MAX_IMAGE_SIDE_PX, 8192, "SPEC-6.5.1");
    }

    /// SPEC-A.2.1: event kinds are fixed.
    #[test]
    fn spec_a_2_1_event_kinds_fixed() {
        assert_eq!(event::POINTER_MOVE, 1);
        assert_eq!(event::TEXT_INPUT, 7);
        assert_eq!(event::IME_COMPOSE, 8);
        assert_eq!(event::POINTER_LEAVE, 9, "new kind, new number");
        assert_eq!(event::FOCUS, 10);
        assert_eq!(event::FETCH_DONE, 20);
        assert_eq!(event::VISIBILITY, 30);
        assert_eq!(event::BUDGET, 31);
        assert_eq!(event::CAPABILITY, 32);
    }

    /// SPEC-A.4.1, SPEC-8.2.1, SPEC-A.2.1: the six capabilities of 1.0 have
    /// the ids 1..=6 of appendix A, in the order the spec lists them, and
    /// names round-trip.
    #[test]
    fn spec_a_4_1_capability_ids() {
        assert_eq!(cap::NAMES.len(), 6);
        assert_eq!(cap::MAX, 6);
        assert_eq!(
            (
                cap::NET,
                cap::STORAGE,
                cap::CLIPBOARD,
                cap::HIRES_TIME,
                cap::IME,
                cap::PERSIST_FRAME
            ),
            (1, 2, 3, 4, 5, 6)
        );
        assert_eq!(cap::name(cap::NET), Some("net"));
        assert_eq!(cap::name(cap::IME), Some("ime"));
        assert_eq!(cap::name(cap::PERSIST_FRAME), Some("persist_frame"));
        assert_eq!(cap::name(0), None);
        assert_eq!(cap::name(7), None);
        for (i, n) in cap::NAMES.iter().enumerate() {
            assert_eq!(cap::id(n), Some(i as i32 + 1));
            assert_eq!(cap::name(i as i32 + 1), Some(*n));
        }
        assert_eq!(cap::id("file"), None, "1.1 capabilities are not in 1.0");
    }

    /// SPEC-10.3.1, SPEC-10.3.2: the host acts on Tab (USB HID 43) itself,
    /// backwards with Shift (225 left, 229 right, modifier bit 1), and
    /// leaves Enter (40) and Escape (41) to the module; exactly the eight
    /// interactive roles take focus.
    #[test]
    fn spec_10_3_2_focusable_roles() {
        assert_eq!((key::TAB, key::ENTER, key::ESCAPE), (43, 40, 41));
        assert_eq!((key::SHIFT_LEFT, key::SHIFT_RIGHT), (225, 229));
        assert_eq!((key::TAB, key::ENTER, key::ESCAPE), (0x2B, 0x28, 0x29));
        assert_eq!(modifier::SHIFT, 1, "Shift+Tab is Tab with modifier bit 1");
        for r in 1..=role::MAX {
            let expect = matches!(
                r,
                role::LINK
                    | role::BUTTON
                    | role::TEXTBOX
                    | role::CHECKBOX
                    | role::RADIO
                    | role::MENUITEM
                    | role::TAB
                    | role::SLIDER
            );
            assert_eq!(role::is_focusable(r), expect, "{}", role::name(r).unwrap());
        }
        assert!(!role::is_focusable(0) && !role::is_focusable(25));
        assert_eq!(role::FOCUSABLE.len(), 8);
    }

    /// SPEC-6.4.2, SPEC-5.2.5: the five built-in roles are the resource
    /// ids −1 sans, −2 serif, −3 mono, −4 ui, −5 emoji; nothing else is a
    /// role, and 0 (the module) is never a font.
    #[test]
    fn spec_6_4_2_font_roles() {
        assert_eq!(
            (font::SANS, font::SERIF, font::MONO, font::UI, font::EMOJI),
            (-1, -2, -3, -4, -5)
        );
        assert_eq!(font::MIN, -5);
        assert_eq!(font::NAMES, ["sans", "serif", "mono", "ui", "emoji"]);
        for (i, n) in font::NAMES.iter().enumerate() {
            assert_eq!(font::name(-(i as i32) - 1), Some(*n));
        }
        assert_eq!(font::name(0), None, "the module is not a font");
        assert_eq!(font::name(1), None, "a package resource, not a role");
        assert_eq!(font::name(-6), None);
    }

    /// SPEC-5.2.5: `text_style.weight` is 1..=1000 as in CSS; a host clamps
    /// the argument and picks the nearest face it has, the heavier on a tie.
    #[test]
    fn spec_5_2_5_weight_range_and_nearest_face() {
        assert_eq!((weight::MIN, weight::MAX), (1, 1000));
        assert_eq!((weight::NORMAL, weight::BOLD), (400, 700));
        assert_eq!(weight::clamp(0), 1);
        assert_eq!(weight::clamp(-5), 1);
        assert_eq!(weight::clamp(1001), 1000);
        assert_eq!(weight::clamp(i32::MAX), 1000);
        assert_eq!(weight::clamp(i32::MIN), 1);
        assert_eq!(weight::clamp(550), 550);
        // The reference client's sans family: 400 and 700.
        let faces = [400, 700];
        assert_eq!(weight::nearest(400, &faces), Some(400));
        assert_eq!(weight::nearest(549, &faces), Some(400), "nearer to 400");
        assert_eq!(
            weight::nearest(550, &faces),
            Some(700),
            "a tie goes heavier"
        );
        assert_eq!(weight::nearest(600, &faces), Some(700));
        assert_eq!(weight::nearest(1000, &faces), Some(700));
        assert_eq!(weight::nearest(0, &faces), Some(400), "clamped first");
        assert_eq!(weight::nearest(5000, &faces), Some(700));
        // A single face takes every weight; the order of the list is irrelevant.
        assert_eq!(weight::nearest(900, &[400]), Some(400));
        assert_eq!(weight::nearest(550, &[700, 400]), Some(700));
        assert_eq!(weight::nearest(300, &[100, 500, 300]), Some(300));
        assert_eq!(weight::nearest(400, &[]), None);
    }

    /// SPEC-A.2.2, SPEC-A.2.1: the buttons are 1 primary, 2 secondary,
    /// 3 middle, 4 back, 5 forward and nothing else; `POINTER_MOVE` carries
    /// them as a mask with bit `n - 1` per button `n`.
    #[test]
    fn spec_a_2_2_pointer_buttons() {
        assert_eq!(
            (
                button::PRIMARY,
                button::SECONDARY,
                button::MIDDLE,
                button::BACK,
                button::FORWARD
            ),
            (1, 2, 3, 4, 5)
        );
        assert_eq!(button::MAX, 5);
        assert_eq!(
            [1, 2, 3, 4, 5].map(button::mask),
            [1, 2, 4, 8, 16],
            "bit n - 1 for button n"
        );
        assert_eq!(button::mask(0), 0);
        assert_eq!(button::mask(6), 0);
        assert_eq!(button::mask(-1), 0);
        let held = button::mask(button::PRIMARY) | button::mask(button::BACK);
        assert_eq!(held, 0b1001);
        assert_eq!(button::name(button::PRIMARY), Some("primär"));
        assert_eq!(button::name(button::FORWARD), Some("framåt"));
        assert_eq!(button::name(0), None);
        assert_eq!(button::name(6), None);
        assert_eq!(button::NAMES.len(), button::MAX as usize);
    }

    /// SPEC-A.5.1, SPEC-A.2.1: the modifier bits are Shift 1, Ctrl 2, Alt 4,
    /// Meta 8 and nothing else; they combine as a mask.
    #[test]
    fn spec_a_5_1_modifier_bits() {
        assert_eq!(
            (
                modifier::SHIFT,
                modifier::CTRL,
                modifier::ALT,
                modifier::META
            ),
            (1, 2, 4, 8)
        );
        let all = modifier::SHIFT | modifier::CTRL | modifier::ALT | modifier::META;
        assert_eq!(all, 15, "four distinct bits, no overlap");
    }

    /// SPEC-A.3.1, SPEC-10.1.2: roles 1..24 are the only roles and each has one name.
    #[test]
    fn spec_a_3_1_roles_range() {
        assert_eq!(role::TEXT, 1);
        assert_eq!(role::SEPARATOR, 24);
        assert_eq!(role::MAX, 24);
        assert_eq!(role::name(0), None);
        assert_eq!(role::name(25), None);
        assert_eq!(role::name(role::TEXT), Some("text"));
        assert_eq!(role::name(role::MAIN), Some("main"));
        assert_eq!(role::name(role::SEPARATOR), Some("separator"));
    }

    /// SPEC-9.3.1, SPEC-9.3.2: the host's byte caps are the normative values and
    /// agree with the wire format they feed (SPEC-C.1.1, SPEC-C.1.2) and with each other.
    #[test]
    fn spec_9_3_1_byte_caps_consistent() {
        assert_eq!(limits::MAX_TEXT_BYTES, u32::from(u16::MAX), "TEXT len: u16");
        assert_eq!(
            limits::MAX_PATH_BYTES,
            u32::from(u16::MAX) * 9,
            "PATH n: u16"
        );
        assert_eq!(limits::MAX_SEM_NODES_PER_FRAME, limits::MAX_OPS_PER_FRAME);
        assert_eq!(limits::MAX_LINKS_PER_FRAME, 4096, "links per frame");
        for cap in [
            limits::MAX_LOG_BYTES,
            limits::MAX_TEXT_BYTES,
            limits::MAX_PATH_BYTES,
            limits::MAX_SEM_TEXT_BYTES,
            limits::MAX_URL_BYTES,
            limits::MAX_FETCH_BODY_BYTES,
            limits::MAX_STATE_KEY_BYTES,
            limits::MAX_STATE_VALUE_BYTES,
            limits::MAX_CLIPBOARD_BYTES,
        ] {
            assert!(cap > 0 && cap <= limits::MAX_FRAME_TEXT_BYTES, "{cap}");
            assert!(i32::try_from(cap).is_ok(), "caps compare with i32 len");
        }
        const _: () = assert!(limits::MAX_SEM_TEXT_BYTES <= limits::MAX_TEXT_BYTES);
        const _: () = assert!(limits::MAX_STATE_KEY_BYTES < limits::MAX_STATE_VALUE_BYTES);
    }

    /// SPEC-5.3.5, SPEC-A.1.1, SPEC-A.2.1, SPEC-A.5.1, SPEC-C.1.1: the
    /// tables the frozen listing (`docs/ABI-1.0.md`) is generated from agree
    /// with the constants: every named argument list has the arity and types
    /// of its signature, every status code, event kind, modifier bit and
    /// opcode has exactly one entry, and the reserved opcodes are nobody's.
    #[test]
    fn spec_5_3_5_listing_tables_agree_with_constants() {
        for s in EXPORTS.iter().chain(IMPORTS) {
            let named: std::vec::Vec<&str> = s
                .args
                .split(',')
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .collect();
            assert_eq!(named.len(), s.params.len(), "{}: {}", s.name, s.args);
            for (arg, ty) in named.iter().zip(s.params) {
                let (name, t) = arg
                    .split_once(": ")
                    .unwrap_or_else(|| panic!("{}: {arg}", s.name));
                assert!(!name.is_empty());
                assert_eq!(t, ty.name(), "{}: {arg}", s.name);
            }
        }
        assert_eq!(err::ALL.len(), 15);
        for (code, name) in err::ALL {
            assert_eq!(err::name(code), Some(name));
            assert_eq!(err::ALL.iter().filter(|(c, _)| *c == code).count(), 1);
        }
        assert_eq!(err::name(-99), None);
        assert_eq!(event::ALL.len(), 14);
        for k in event::ALL {
            assert_eq!(event::name(k.kind), Some(k.name));
            assert_eq!(event::ALL.iter().filter(|o| o.kind == k.kind).count(), 1);
        }
        assert_eq!(event::name(99), None);
        assert_eq!(
            event::ALL.map(|k| k.kind),
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 30, 31, 32]
        );
        assert_eq!(modifier::ALL.map(|(b, _)| b), [1, 2, 4, 8]);
        assert_eq!(
            op::ALL.map(|o| o.code),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF]
        );
        for o in op::ALL {
            assert!(!op::RESERVED.contains(&o.code), "{}", o.name);
        }
        assert_eq!(op::RESERVED, [0x07, 0x08]);
    }

    /// SPEC-C.1.1, SPEC-C.1.3: opcode values are fixed; 0x07 and 0x08 are
    /// reserved (the withdrawn `LINE` and `SHADOW`) and no opcode uses them.
    #[test]
    fn spec_c_1_1_opcodes_fixed() {
        assert_eq!(op::RECT, 0x01);
        assert_eq!(op::TEXT, 0x02);
        assert_eq!(op::IMAGE, 0x03);
        assert_eq!(op::PATH, 0x04);
        assert_eq!(op::CLIP_PUSH, 0x05);
        assert_eq!(op::CLIP_POP, 0x06);
        assert_eq!(op::END, 0xFF);
        let defined = [
            op::RECT,
            op::TEXT,
            op::IMAGE,
            op::PATH,
            op::CLIP_PUSH,
            op::CLIP_POP,
            op::END,
        ];
        assert!(!defined.contains(&0x07) && !defined.contains(&0x08));
    }

    /// SPEC-D.1.1: ABI 1.1 answers 101 and minor 1, and every import,
    /// opcode and code of 1.0 is still there with the same signature and
    /// number: the tables of 1.0 are untouched and 1.1 only appends.
    /// `docs/ABI-1.0.md`, generated from the 1.0 tables alone, is the byte
    /// for byte check (`spec_5_3_5_abi_listing_is_frozen` in `vy-cli`).
    #[test]
    fn spec_d_1_1_abi_1_1_only_adds() {
        assert_eq!(IMPORTS.len(), 32);
        let all: [(&Sig, u32); 37] = {
            let mut it = imports();
            core::array::from_fn(|_| it.next().unwrap())
        };
        assert_eq!(IMPORTS_1_1.len(), 5);
        for (i, (sig, minor)) in all.iter().enumerate() {
            if i < 32 {
                assert_eq!((**sig, *minor), (IMPORTS[i], 0), "import {}", i + 1);
            } else {
                assert_eq!(*minor, 1, "{}", sig.name);
                assert!(IMPORTS.iter().all(|s| s.name != sig.name), "{}", sig.name);
            }
            assert_eq!(import(sig.name), Some(*sig));
            assert_eq!(import_since(sig.name), Some(*minor));
        }
        assert_eq!(import_since("dl_image"), Some(0));
        assert_eq!(import_since("no_such_import"), None);
        // The opcodes of 1.0 keep their bytes; what 1.1 adds takes new ones,
        // never a reserved one.
        assert_eq!(
            op::ALL.map(|o| o.code),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF]
        );
        for added in op::ADDED_1_1 {
            assert!(op::ALL
                .iter()
                .all(|o| o.code != added.code && o.name != added.name));
            assert!(!op::RESERVED.contains(&added.code), "{}", added.name);
        }
    }

    /// SPEC-D.5.1, SPEC-D.5.3, SPEC-D.5.4, SPEC-D.6.1, SPEC-D.6.2: the
    /// fields a page writes into its memory add up to the bytes the
    /// imports read: a vertex to 36, what `dl_mesh` reads to 72, and what
    /// `dl_scene` reads, the fields of `SCENE`, to 172. `MESH` holds the
    /// same values as `dl_mesh` reads, with the model's id first and
    /// `image` and `flags` narrowed.
    #[test]
    fn spec_d_5_1_what_a_page_writes_adds_up() {
        // "a, b[3]: f32; c: u8" as its bytes.
        fn bytes(fields: &str) -> u32 {
            fields
                .split(';')
                .map(|group| {
                    let (names, ty) = group.rsplit_once(':').expect(group);
                    let size = match ty.trim() {
                        "f32" | "u32" | "i32" => 4,
                        "u16" => 2,
                        "u8" => 1,
                        other => panic!("{other}"),
                    };
                    let count: u32 = names
                        .split(',')
                        .map(|name| match name.trim().split_once('[') {
                            Some((_, n)) => n.trim_end_matches(']').parse().expect(name),
                            None => 1,
                        })
                        .sum();
                    count * size
                })
                .sum()
        }
        assert_eq!(bytes(m3::VERTEX_FIELDS), m3::VERTEX_BYTES);
        assert_eq!(bytes(m3::MESH_ARG_FIELDS), m3::MESH_ARG_BYTES);
        let [sprite, scene, mesh] = op::ADDED_1_1;
        assert_eq!(1 + bytes(sprite.fields), 28);
        assert_eq!(bytes(scene.fields), m3::SCENE_ARG_BYTES);
        assert_eq!(1 + bytes(scene.fields), 173);
        assert_eq!(1 + bytes(mesh.fields), 72);
        assert_eq!(
            (sprite.bytes, scene.bytes, mesh.bytes),
            ("28", "173", "72"),
            "the tables say what the fields add up to"
        );
        assert!(m3::MODEL_FIELDS.starts_with("n: u32; k: u32;"));
        assert_eq!(m3::MODEL_HEADER_BYTES, 8);
        assert_eq!(
            mesh.fields.replace("model: u32; ", ""),
            m3::MESH_ARG_FIELDS
                .replace("image: i32", "image: u16")
                .replace("flags: i32", "flags: u8")
        );
    }

    /// SPEC-D.3.4, SPEC-D.5.4, SPEC-D.6.1, SPEC-D.7.2, SPEC-D.7.4,
    /// SPEC-D.7.5: the numbers of the frozen rules, as the appendix has
    /// them. They are here so that the listing holds them and its digest
    /// notices a change; the renderer takes them from here.
    #[test]
    fn spec_d_7_5_the_numbers_of_the_rules() {
        assert_eq!(sprite::MAX_MAGNITUDE, (1u32 << 24) as f32);
        assert_eq!(sprite::MAX_EDGE, 2f32.powi(31));
        assert_eq!(m3::MAX_COLOUR, 2.0);
        assert_eq!(m3::SAMPLES, [(6, 14), (14, 10), (2, 6), (10, 2)]);
        assert_eq!(m3::GLOSS_EXPONENT, (8.0, 120.0));
        assert_eq!(m3::SHADOW_MAP_SIDE, 2048);
        assert_eq!(m3::SHADOW_OFFSET, 2.8);
        assert_eq!(m3::SHADOW_MARGIN_DIVISOR, 1000.0);
        assert_eq!(m3::SHADOW_TAPS, 3);
    }

    /// SPEC-D.2.1: `dl_sprite` is import 33 with four `f32` and six `i32`
    /// parameters and an `i32` result, the first import 1.1 adds.
    /// SPEC-D.3.1, SPEC-D.3.3: its opcode is 0x09 and its flags are bits 0
    /// and 1.
    #[test]
    fn spec_d_2_1_dl_sprite_signature() {
        assert_eq!(IMPORTS_1_1.len(), 5);
        let (sig, minor) = imports().nth(32).unwrap();
        assert_eq!((sig.name, minor), ("dl_sprite", 1));
        assert_eq!(
            sig.params,
            [F32, F32, F32, F32, I32, I32, I32, I32, I32, I32]
        );
        assert_eq!(sig.result, Some(I32));
        assert_eq!(
            sig.args,
            "x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32"
        );
        assert_eq!(sig.args.split(", ").count(), sig.params.len());
        assert_eq!(op::SPRITE, 0x09);
        assert_eq!(
            (
                op::ADDED_1_1[0].code,
                op::ADDED_1_1[0].name,
                op::ADDED_1_1[0].bytes
            ),
            (0x09, "SPRITE", "28")
        );
        assert_eq!(
            (sprite::MIRROR_X, sprite::MIRROR_Y, sprite::KNOWN),
            (1, 2, 3)
        );
    }

    /// SPEC-D.5.1–D.5.4: the 3D layer's imports are 34 to 37, in that
    /// order, with these signatures. SPEC-D.6.1, SPEC-D.6.2: `SCENE` is
    /// 0x0A, 173 bytes, and `MESH` 0x0B, 72 bytes, and what the calls read
    /// is each opcode less its first byte (`MESH` reads its `image` and
    /// `flags` as `i32`: two and three bytes more, one less for `u16`).
    #[test]
    fn spec_d_5_1_the_3d_imports_and_opcodes() {
        assert_eq!(imports().filter(|(_, m)| *m <= 1).count(), 37);
        let named: [(&str, &[Ty], &str); 4] = {
            let mut it = imports().skip(33).map(|(s, minor)| {
                assert_eq!((minor, s.result), (1, Some(I32)), "{}", s.name);
                (s.name, s.params, s.args)
            });
            core::array::from_fn(|_| it.next().unwrap())
        };
        assert_eq!(
            named,
            [
                ("m3_model", &[I32, I32][..], "ptr: i32, len: i32"),
                ("m3_drop", &[I32][..], "model: i32"),
                ("dl_scene", &[I32][..], "ptr: i32"),
                ("dl_mesh", &[I32, I32][..], "model: i32, ptr: i32"),
            ]
        );
        assert_eq!((op::SCENE, op::MESH), (0x0A, 0x0B));
        assert_eq!(
            op::ADDED_1_1.map(|o| (o.code, o.name, o.bytes)),
            [
                (0x09, "SPRITE", "28"),
                (0x0A, "SCENE", "173"),
                (0x0B, "MESH", "72")
            ]
        );
        assert_eq!(1 + m3::SCENE_ARG_BYTES, 173);
        assert_eq!(1 + 4 + 48 + 2 + 12 + 4 + 1, 72);
        assert_eq!(48 + 4 + 12 + 4 + 4, m3::MESH_ARG_BYTES);
        assert_eq!(
            (m3::UNLIT, m3::CASTS, m3::RECEIVES, m3::KNOWN),
            (1, 2, 4, 7)
        );
        assert_eq!(m3::MAX_MODEL_BYTES, 8 + 36 * 65_536 + 6_000_000);
        assert_eq!(m3::MAX_MAGNITUDE, (1u32 << 20) as f32);
    }

    /// SPEC-E.1.1: ABI 1.2 only appends: the imports of 1.0 and 1.1 keep
    /// their numbers, minor versions and signatures, and the event kinds
    /// of 1.0 theirs. (A 1.2 client answered 102; this one is of a later
    /// minor version, `spec_f_1_1_abi_1_3_only_adds`.)
    #[test]
    fn spec_e_1_1_abi_1_2_only_adds() {
        let all: [(&Sig, u32); 38] = {
            let mut it = imports();
            core::array::from_fn(|_| it.next().unwrap())
        };
        assert_eq!(IMPORTS_1_2.len(), 1);
        for (i, (sig, minor)) in all.iter().enumerate() {
            let want = match i {
                0..=31 => (IMPORTS[i], 0),
                32..=36 => (IMPORTS_1_1[i - 32], 1),
                _ => (IMPORTS_1_2[i - 37], 2),
            };
            assert_eq!((**sig, *minor), want, "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(*minor));
        }
        assert_eq!(event::ALL.len(), 14);
        for k in event::ADDED_1_2 {
            assert!(event::name(k.kind).is_none(), "{} is new", k.name);
            assert_eq!(event::name_any(k.kind), Some(k.name));
        }
        assert_eq!(event::name_any(event::FOCUS), Some("FOCUS"));
    }

    /// SPEC-E.2.1: `pointer_lock` is import 38, `(i32) -> i32`, of 1.2;
    /// `POINTER_LOCK` and `POINTER_DELTA` are kinds 11 and 12 with the
    /// arguments of the table, and the reasons of a release are 0–3.
    #[test]
    fn spec_e_2_1_pointer_lock_signature() {
        let (sig, minor) = imports().nth(37).unwrap();
        assert_eq!(
            (sig.name, sig.params, sig.result, sig.args, minor),
            ("pointer_lock", &[I32][..], Some(I32), "on: i32", 2)
        );
        assert_eq!((event::POINTER_LOCK, event::POINTER_DELTA), (11, 12));
        assert_eq!(
            event::ADDED_1_2.map(|k| (k.kind, k.name, k.args)),
            [
                (
                    11,
                    "POINTER_LOCK",
                    ["1 låst / 0 släppt", "varför den släpptes", "-", "-"]
                ),
                (
                    12,
                    "POINTER_DELTA",
                    ["dx × 100", "dy × 100", "knappar", "modifierare"]
                ),
            ]
        );
        assert_eq!(
            lock::NAMES.map(|(v, _)| v),
            [
                lock::BY_PAGE,
                lock::BY_USER,
                lock::BY_CLIENT,
                lock::UNAVAILABLE,
                lock::UNSUPPORTED
            ]
        );
        assert_eq!(lock::NAMES.map(|(v, _)| v), [0, 1, 2, 3, 4]);
    }

    /// SPEC-F.1.1: ABI 1.3 only appends: the 38 imports of 1.0, 1.1 and
    /// 1.2 keep their numbers, minor versions and signatures; no event
    /// kind and no opcode is added or changed. (A 1.3 client answered
    /// 103; this one is of a later minor version,
    /// `spec_g_1_1_abi_1_4_only_adds`.)
    #[test]
    fn spec_f_1_1_abi_1_3_only_adds() {
        assert_eq!(IMPORTS_1_3.len(), 3);
        for (i, (sig, minor)) in imports().take(41).enumerate() {
            let want = match i {
                0..=31 => (IMPORTS[i], 0),
                32..=36 => (IMPORTS_1_1[i - 32], 1),
                37 => (IMPORTS_1_2[0], 2),
                _ => (IMPORTS_1_3[i - 38], 3),
            };
            assert_eq!((*sig, minor), want, "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(minor));
        }
        // A name is one import, whatever version added it.
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
        assert_eq!(event::ALL.len(), 14);
    }

    /// SPEC-F.2.1: `snd_sample`, `snd_drop` and `snd_play` are imports 39
    /// to 41 of 1.3, with the signatures of the table; the limits are
    /// those of SPEC-F.2.2, SPEC-F.2.4 and SPEC-F.2.6.
    #[test]
    fn spec_f_2_1_sound_signatures() {
        let got: std::vec::Vec<_> = imports()
            .skip(38)
            .take(3)
            .map(|(s, m)| (s.name, s.params.len(), s.result, s.args, m))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "snd_sample",
                    3,
                    Some(I32),
                    "ptr: i32, len: i32, rate: i32",
                    3
                ),
                ("snd_drop", 1, Some(I32), "sound: i32", 3),
                (
                    "snd_play",
                    4,
                    Some(I32),
                    "sound: i32, left: i32, right: i32, pitch: i32",
                    3
                ),
            ]
        );
        assert!(IMPORTS_1_3
            .iter()
            .all(|s| s.params.iter().all(|p| *p == I32)));
        assert_eq!(
            (
                snd::MAX_SOUND_BYTES,
                snd::MAX_TOTAL_BYTES,
                snd::MAX_SOUNDS,
                snd::MIN_RATE,
                snd::MAX_RATE
            ),
            (4 << 20, 16 << 20, 256, 8_000, 48_000)
        );
        assert_eq!(
            (
                snd::MAX_GAIN,
                snd::MIN_PITCH,
                snd::MAX_PITCH,
                snd::MAX_PLAYS_PER_FRAME,
                snd::MAX_VOICES
            ),
            (1_000, 250, 4_000, 64, 32)
        );
    }

    /// SPEC-G.1.1: ABI 1.4 only appends: the 41 imports of 1.0 to 1.3 keep
    /// their numbers, minor versions and signatures, the event kinds of 1.0
    /// and 1.2 theirs, and the capabilities of 1.0 their ids; no opcode is
    /// added or changed. SPEC-G.1.2 (the freeze) is held in `vy-cli`
    /// (`spec_g_1_2_abi_1_4_listing_is_frozen`); that a 1.5 client answers
    /// 105 is `spec_h_1_1_abi_1_5_only_adds`, and 1.5 is frozen too
    /// (`spec_h_1_2_abi_1_5_listing_is_frozen`).
    #[test]
    fn spec_g_1_1_abi_1_4_only_adds() {
        assert_eq!(IMPORTS_1_4.len(), 1);
        for (i, (sig, minor)) in imports().take(42).enumerate() {
            let want = match i {
                0..=31 => (IMPORTS[i], 0),
                32..=36 => (IMPORTS_1_1[i - 32], 1),
                37 => (IMPORTS_1_2[0], 2),
                38..=40 => (IMPORTS_1_3[i - 38], 3),
                _ => (IMPORTS_1_4[i - 41], 4),
            };
            assert_eq!((*sig, minor), want, "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(minor));
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
        assert_eq!(event::ALL.len(), 14);
        assert_eq!(event::ADDED_1_2.len(), 2);
        assert_eq!(op::ALL.len(), 7);
        assert_eq!((cap::MAX, cap::NAMES.len()), (6, 6));
    }

    /// SPEC-H.1.1: ABI 1.5 only appends: the 42 imports of 1.0 to 1.4 keep
    /// their numbers, minor versions and signatures, and 1.5 adds imports
    /// 43 to 45 and the opcodes 0x0C to 0x0E, which no earlier version has
    /// and none reserves; no event kind or capability is added. That a 1.6
    /// client answers 106 is `spec_i_1_1_abi_1_6_only_adds`.
    #[test]
    fn spec_h_1_1_abi_1_5_only_adds() {
        assert_eq!(IMPORTS_1_5.len(), 3);
        for (i, (sig, minor)) in imports().take(45).enumerate() {
            let want = match i {
                0..=31 => (IMPORTS[i], 0),
                32..=36 => (IMPORTS_1_1[i - 32], 1),
                37 => (IMPORTS_1_2[0], 2),
                38..=40 => (IMPORTS_1_3[i - 38], 3),
                41 => (IMPORTS_1_4[0], 4),
                _ => (IMPORTS_1_5[i - 42], 5),
            };
            assert_eq!((*sig, minor), want, "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(minor));
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
        let earlier: std::vec::Vec<u8> = op::ALL
            .iter()
            .chain(&op::ADDED_1_1)
            .map(|o| o.code)
            .chain(op::RESERVED)
            .chain([op::END])
            .collect();
        assert_eq!(
            op::ADDED_1_5.map(|o| (o.code, o.name, o.bytes)),
            [
                (0x0C, "LOOK", "17"),
                (0x0D, "LIGHT", "29"),
                (0x0E, "GLASS", "76")
            ]
        );
        for o in op::ADDED_1_5 {
            assert!(!earlier.contains(&o.code), "{:#04x}", o.code);
        }
        assert_eq!(event::ALL.len(), 14);
        assert_eq!((cap::MAX, cap::NAMES.len()), (6, 6));
    }

    /// SPEC-H.2.2 to SPEC-H.2.5: `dl_look`, `dl_light` and `dl_glass` are
    /// imports 43 to 45 with the signatures of the table; what they read
    /// is 16, 28 and 76 bytes, the opcodes' fields after the opcode (with
    /// `image` and `flags` as `i32` for `dl_glass`), and the limits are
    /// the appendix's.
    #[test]
    fn spec_h_2_2_light_and_glass_signatures() {
        let got: std::vec::Vec<_> = imports()
            .skip(42)
            .take(3)
            .map(|(s, m)| (s.name, s.params, s.result, s.args, m))
            .collect();
        assert_eq!(
            got,
            [
                ("dl_look", &[I32][..], Some(I32), "ptr: i32", 5),
                ("dl_light", &[I32][..], Some(I32), "ptr: i32", 5),
                (
                    "dl_glass",
                    &[I32, I32][..],
                    Some(I32),
                    "model: i32, ptr: i32",
                    5
                ),
            ]
        );
        assert_eq!(
            (m3::LOOK_ARG_BYTES, m3::LIGHT_ARG_BYTES, m3::GLASS_ARG_BYTES),
            (16, 28, 76)
        );
        // The opcode is one byte, `model` four, and `image` and `flags`
        // two and three bytes fewer than the call's `i32`s.
        assert_eq!(1 + m3::LOOK_ARG_BYTES, 17);
        assert_eq!(1 + m3::LIGHT_ARG_BYTES, 29);
        assert_eq!(1 + 4 + m3::GLASS_ARG_BYTES - 2 - 3, 76);
        assert_eq!(
            (m3::UNLIT, m3::ADDITIVE, m3::RECEIVES, m3::GLASS_KNOWN),
            (1, 2, 4, 7)
        );
        assert_eq!(m3::MAX_LIGHTS, 16);
        assert_eq!(m3::MAX_LIGHT_COLOUR, 64.0);
        assert_eq!(m3::MIN_REACH, 1.0 / 1_048_576.0);
        assert_eq!(m3::EXPOSURE, (1.0 / 1_048_576.0, 64.0));
        assert_eq!((m3::MAX_BLOOM_FROM, m3::MAX_HAZE), (64.0, 4.0));
        assert_eq!(m3::BLOOM_LEVELS, 5);
        assert_eq!(m3::BLOOM_TAPS.iter().sum::<u32>(), 16);
    }

    /// SPEC-I.1.1: ABI 1.6 only appends: the 45 imports of 1.0 to 1.5
    /// keep their numbers, minor versions and signatures, and 1.6 adds
    /// imports 46 to 48 and the opcodes 0x0F to 0x11, which no earlier
    /// version has and none reserves; no event kind or capability is
    /// added. That a 1.7 client answers 107 is
    /// `spec_j_1_1_abi_1_7_only_adds`.
    #[test]
    fn spec_i_1_1_abi_1_6_only_adds() {
        assert_eq!(IMPORTS_1_6.len(), 3);
        for (i, (sig, minor)) in imports().take(48).enumerate() {
            let want = match i {
                0..=31 => (IMPORTS[i], 0),
                32..=36 => (IMPORTS_1_1[i - 32], 1),
                37 => (IMPORTS_1_2[0], 2),
                38..=40 => (IMPORTS_1_3[i - 38], 3),
                41 => (IMPORTS_1_4[0], 4),
                42..=44 => (IMPORTS_1_5[i - 42], 5),
                _ => (IMPORTS_1_6[i - 45], 6),
            };
            assert_eq!((*sig, minor), want, "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(minor));
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
        let earlier: std::vec::Vec<u8> = op::ALL
            .iter()
            .chain(&op::ADDED_1_1)
            .chain(&op::ADDED_1_5)
            .map(|o| o.code)
            .chain(op::RESERVED)
            .chain([op::END])
            .collect();
        assert_eq!(
            op::ADDED_1_6.map(|o| (o.code, o.name, o.bytes)),
            [
                (0x0F, "SHADE", "15"),
                (0x10, "GRADE", "21"),
                (0x11, "RELIEF", "7")
            ]
        );
        for o in op::ADDED_1_6 {
            assert!(!earlier.contains(&o.code), "{:#04x}", o.code);
        }
        assert_eq!(event::ALL.len(), 14);
        assert_eq!((cap::MAX, cap::NAMES.len()), (6, 6));
    }

    /// SPEC-K.1.1: ABI 1.8 only appends: the 51 imports of 1.0 to 1.7
    /// keep their numbers, minor versions and signatures, and 1.8 adds
    /// imports 52 to 61; no name is there twice. What 1.9
    /// adds is in `spec_l_1_1_abi_1_9_only_adds`.
    #[test]
    fn spec_k_1_1_a_1_8_client_returns_108() {
        assert!(imports().count() >= 61);
        for (i, (sig, minor)) in imports().enumerate().skip(51).take(10) {
            assert_eq!((*sig, minor), (IMPORTS_1_8[i - 51], 8), "import {}", i + 1);
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
    }

    /// SPEC-J.1.1: ABI 1.7 only appends: the 48 imports of 1.0 to 1.6
    /// keep their numbers, minor versions and signatures, and 1.7 adds
    /// imports 49 to 51, the event kind 22 and the capability 8, which no
    /// earlier version has; no opcode is added.
    #[test]
    fn spec_j_1_1_abi_1_7_only_adds() {
        assert!(imports().count() >= 51);
        for (i, (sig, minor)) in imports().enumerate().skip(48).take(3) {
            assert_eq!((*sig, minor), (IMPORTS_1_7[i - 48], 7), "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(7));
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
        assert_eq!(
            event::ADDED_1_7.map(|k| (k.kind, k.name)),
            [(22, "MSG_DONE")]
        );
        for k in event::ALL
            .iter()
            .chain(&event::ADDED_1_2)
            .chain(&event::ADDED_1_4)
        {
            assert_ne!(k.kind, event::MSG_DONE, "{}", k.name);
        }
        assert_eq!(event::name_any(22), Some("MSG_DONE"));
        assert_eq!(cap::ADDED_1_7, [(8, "messaging")]);
        assert_eq!(
            (
                cap::name_any(8),
                cap::id_any("messaging"),
                cap::since("messaging")
            ),
            (Some("messaging"), Some(8), Some(7))
        );
        assert_eq!((cap::name(8), cap::id("messaging")), (None, None));
        assert_eq!(event::ALL.len(), 14);
        assert_eq!((cap::MAX, cap::NAMES.len()), (6, 6));
    }

    /// SPEC-K.2.3 to SPEC-K.2.12, SPEC-K.3.1 to SPEC-K.3.3: the ten
    /// imports, three event kinds and three opcodes of bilaga K, with
    /// numbers no earlier version has, and the fixed looks and limits of
    /// SPEC-K.2.2 and SPEC-K.2.4. The imports join [`imports`] with the
    /// host that answers them.
    /// SPEC-L.33.1: the event's number, its fourteen bits and the halves.
    #[test]
    fn spec_l_33_1_the_pad_is_one_event_of_four_numbers() {
        use super::pad;
        assert_eq!(event::ADDED_1_9.map(|k| (k.kind, k.name)), [(13, "PAD")]);
        for k in event::ALL
            .iter()
            .chain(&event::ADDED_1_2)
            .chain(&event::ADDED_1_4)
            .chain(&event::ADDED_1_7)
            .chain(&event::ADDED_1_8)
        {
            assert_ne!(k.kind, event::PAD, "{}", k.name);
        }
        assert_eq!(event::name_any(13), Some("PAD"));
        for (i, (bit, name)) in pad::NAMES.iter().enumerate() {
            assert_eq!(*bit, 1 << i, "{name}");
        }
        assert_eq!(pad::NAMES.iter().map(|n| n.0).sum::<i32>(), pad::BUTTONS);
        for (x, y) in [(0, 0), (32767, -32767), (-1, 1), (-32767, 32767), (12, -9)] {
            assert_eq!(pad::halves(pad::stick(x, y)), (x, y));
        }
        assert_eq!(pad::halves(pad::stick(-32768, 40000)), (-32767, 32767));
        assert_eq!(pad::halves(pad::triggers(-5, 32767)), (0, 32767));
        // Whatever a device says is cut to the table before a page sees it.
        let wild = pad::clamped([-1, i32::MIN, 0x7FFF_8000, -1]);
        assert_eq!(wild[0], pad::BUTTONS);
        assert_eq!(pad::halves(wild[1]), (0, -32767));
        assert_eq!(pad::halves(wild[2]), (-32767, 32767));
        assert_eq!(wild[3], 0);
        assert_eq!(pad::clamped([0; 4]), [0; 4]);
    }

    #[test]
    fn spec_k_2_sealed_numbers_follow_1_7() {
        let names: std::vec::Vec<_> = IMPORTS_1_8.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "msg_hold",
                "msg_measure",
                "dl_letter",
                "sem_letter",
                "msg_talk",
                "dl_compose",
                "dl_find",
                "msg_forward",
                "msg_copy",
                "msg_drop"
            ]
        );
        for sig in IMPORTS_1_8 {
            assert_eq!(import(sig.name), Some(sig));
            assert_eq!(import_since(sig.name), Some(8));
            assert_eq!(
                sig.args.split(", ").count(),
                sig.params.len(),
                "{}",
                sig.name
            );
            assert_eq!(sig.result, Some(I32));
        }
        assert_eq!(
            event::ADDED_1_8.map(|k| (k.kind, k.name)),
            [(23, "MSG_SIZE"), (24, "MSG_SENT"), (25, "MSG_SHOW")]
        );
        for k in event::ALL
            .iter()
            .chain(&event::ADDED_1_2)
            .chain(&event::ADDED_1_4)
            .chain(&event::ADDED_1_7)
        {
            assert!(!(23..=25).contains(&k.kind), "{}", k.name);
        }
        assert_eq!(event::name_any(25), Some("MSG_SHOW"));
        assert_eq!(
            op::ADDED_1_8.map(|o| (o.code, o.name, o.bytes)),
            [
                (0x12, "LETTER", "27"),
                (0x13, "COMPOSE", "34"),
                (0x14, "FIND", "26")
            ]
        );
        let earlier: std::vec::Vec<u8> = op::ALL
            .iter()
            .chain(&op::ADDED_1_1)
            .chain(&op::ADDED_1_5)
            .chain(&op::ADDED_1_6)
            .map(|o| o.code)
            .chain(op::RESERVED)
            .collect();
        for o in op::ADDED_1_8 {
            assert!(!earlier.contains(&o.code), "{:#04x}", o.code);
        }
        assert_eq!(sealed::LOOK_SIZES, [14.0, 16.0, 20.0, 24.0]);
        assert_eq!(
            (sealed::WIDTH_STEP, sealed::MIN_WIDTH, sealed::MAX_WIDTH),
            (64, 192.0, 16_384.0)
        );
        assert_eq!(
            (
                sealed::MAX_PAIRS,
                sealed::MAX_LETTERS,
                sealed::MAX_TALKS,
                sealed::MAX_TEXT_BYTES
            ),
            (4, 4096, 64, 16 * 1024 * 1024)
        );
        assert_eq!(sealed::MAX_TALK, msg::MAX_SEAL);
    }

    /// SPEC-J.2.2 to SPEC-J.2.4, SPEC-J.2.6: `msg_device`, `msg_seal` and
    /// `msg_open` are imports 49 to 51, each `(ptr: i32, len: i32) -> i32`,
    /// with the limits and values of the appendix.
    #[test]
    fn spec_j_2_2_msg_signatures_and_limits() {
        let got: std::vec::Vec<_> = imports()
            .skip(48)
            .take(3)
            .map(|(s, m)| (s.name, s.params, s.result, s.args, m))
            .collect();
        let sig = |name| (name, &[I32, I32][..], Some(I32), "ptr: i32, len: i32", 7);
        assert_eq!(got, [sig("msg_device"), sig("msg_seal"), sig("msg_open")]);
        assert_eq!((msg::OP_PUBLISH, msg::OP_PROVE), (1, 2));
        assert_eq!((msg::TO_BUNDLE, msg::TO_SESSION), (1, 2));
        assert_eq!((msg::ART_TEXT, msg::ART_DATA), (0, 1));
        assert_eq!(msg::MAX_CHALLENGE, 1024);
        assert_eq!(
            (msg::MAX_TEXT, msg::MAX_SEAL, msg::MAX_ENVELOPE),
            (32_768, 40_960, 40_960)
        );
        assert_eq!((msg::KNOWN, msg::NEW, msg::CHANGED), (0, 1, 2));
        assert_eq!((msg::MAX_PENDING, msg::MAX_REQUESTS_PER_MINUTE), (16, 600));
    }

    /// SPEC-I.2.2 to SPEC-I.2.5: `dl_shade`, `dl_grade` and `dl_relief`
    /// are imports 46 to 48 with the signatures of the table; what they
    /// read is 20, 20 and 8 bytes, the opcodes' fields after the opcode
    /// (with `soft`, `sharp` and `image` as `i32`), and the limits are the
    /// appendix's.
    #[test]
    fn spec_i_2_2_shade_grade_and_relief_signatures() {
        let got: std::vec::Vec<_> = imports()
            .skip(45)
            .take(3)
            .map(|(s, m)| (s.name, s.params, s.result, s.args, m))
            .collect();
        assert_eq!(
            got,
            [
                ("dl_shade", &[I32][..], Some(I32), "ptr: i32", 6),
                ("dl_grade", &[I32][..], Some(I32), "ptr: i32", 6),
                ("dl_relief", &[I32][..], Some(I32), "ptr: i32", 6),
            ]
        );
        assert_eq!(
            (
                m3::SHADE_ARG_BYTES,
                m3::GRADE_ARG_BYTES,
                m3::RELIEF_ARG_BYTES
            ),
            (20, 20, 8)
        );
        // The opcode is one byte; `soft` and `sharp` three bytes fewer each
        // than the call's `i32`s, and `image` two.
        assert_eq!(1 + m3::SHADE_ARG_BYTES - 3 - 3, 15);
        assert_eq!(1 + m3::GRADE_ARG_BYTES, 21);
        assert_eq!(1 + m3::RELIEF_ARG_BYTES - 2, 7);
        assert_eq!(m3::AO_RADIUS, (1.0 / 1_048_576.0, 16.0));
        assert_eq!((m3::MAX_SOFT, m3::MAX_SHARP, m3::MAX_SHAFTS), (4, 16, 4.0));
        assert_eq!(
            m3::GRADE_RANGES,
            [(0.0, 2.0), (0.5, 2.0), (-1.0, 1.0), (0.0, 1.0), (0.0, 1.0)]
        );
        assert_eq!(m3::RELIEF_DEPTH, (1.0 / 1_048_576.0, 1.0));
        assert_eq!(m3::MAX_RELIEFS, 64);
        assert_eq!(m3::AO_POINTS, 16);
        let mut turns = m3::AO_TURNS;
        turns.sort_unstable();
        assert_eq!(turns, core::array::from_fn(|i| i as u8));
        assert_eq!(m3::SHAFT_STEPS, 32);
    }

    /// SPEC-G.2.1, SPEC-8.2.5: `identity` is capability 7, new in 1.4, and
    /// no capability of 1.0 has moved; a manifest of a lower minor version
    /// may not ask for it.
    #[test]
    fn spec_g_2_1_identity_is_capability_seven() {
        assert_eq!(cap::IDENTITY, 7);
        assert_eq!(cap::ADDED_1_4, [(7, "identity")]);
        assert_eq!(cap::name_any(7), Some("identity"));
        assert_eq!(cap::id_any("identity"), Some(7));
        assert_eq!((cap::name(7), cap::id("identity")), (None, None));
        for (i, name) in cap::NAMES.iter().enumerate() {
            assert_eq!(cap::id_any(name), Some(i as i32 + 1));
            assert_eq!(cap::name_any(i as i32 + 1), Some(*name));
            assert_eq!(cap::since(name), Some(0));
        }
        assert_eq!(cap::since("identity"), Some(4));
        assert_eq!(cap::since("annat"), None);
        // Id 8 is 1.7's (`spec_j_1_1_abi_1_7_only_adds`); 9 is nobody's.
        assert_eq!(cap::name_any(9), None);
    }

    /// SPEC-G.2.2, SPEC-G.2.3: `id_sign` is import 42 of 1.4 with the
    /// signature of the table, and its answer is event kind 21, which no
    /// kind of an earlier version has; the limits are those of
    /// SPEC-G.2.2, and an assertion of 1.4 begins `VYA1` (SPEC-G.2.4).
    #[test]
    fn spec_g_2_2_id_sign_signature() {
        let got: std::vec::Vec<_> = imports()
            .skip(41)
            .take(1)
            .map(|(s, m)| (s.name, s.params, s.result, s.args, m))
            .collect();
        assert_eq!(
            got,
            [(
                "id_sign",
                &[I32, I32][..],
                Some(I32),
                "ptr: i32, len: i32",
                4
            )]
        );
        assert_eq!(event::ID_SIGNED, 21);
        assert_eq!(
            event::ADDED_1_4.map(|k| (k.kind, k.name)),
            [(21, "ID_SIGNED")]
        );
        assert!(event::ALL
            .iter()
            .chain(&event::ADDED_1_2)
            .all(|k| k.kind != event::ID_SIGNED));
        assert_eq!(event::name_any(21), Some("ID_SIGNED"));
        assert_eq!(event::name(21), None);
        assert_eq!((id::MAX_CHALLENGE, id::MAX_REQUESTS_PER_MINUTE), (1024, 30));
        assert_eq!(&id::ASSERTION_MAGIC, b"VYA1");
    }

    /// SPEC-M.1.1: a 1.10 client answers 110 and minor 10, and only
    /// appends: the 80 imports of 1.0 to 1.9 keep their numbers, minor
    /// versions and signatures, and 1.10 adds imports 81 to 83. No
    /// opcode, event kind or capability is added: their tables are the
    /// ones the tests of 1.0 to 1.9 hold.
    #[test]
    fn spec_m_1_1_abi_1_10_only_adds() {
        assert_eq!((ABI_MAJOR, ABI_MINOR, ABI_VERSION), (1, 10, 110));
        assert_eq!(imports().count(), 83);
        for (i, (sig, minor)) in imports().enumerate().skip(80) {
            assert_eq!(
                (*sig, minor),
                (IMPORTS_1_10[i - 80], 10),
                "import {}",
                i + 1
            );
            assert_eq!(import_since(sig.name), Some(10));
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
    }

    /// SPEC-L.1.1: ABI 1.9 only appends (that a 1.10 client answers 110 is
    /// `spec_m_1_1_abi_1_10_only_adds`): the 61 imports of 1.0 to 1.8 keep their numbers, minor versions and
    /// signatures, and 1.9 adds imports 62 to 80 and the opcodes 0x15 to
    /// 0x25, which no earlier version has and none reserves; no event kind
    /// or capability is added.
    #[test]
    fn spec_l_1_1_abi_1_9_only_adds() {
        assert!(imports().count() >= 80);
        for (i, (sig, minor)) in imports().enumerate().skip(61).take(19) {
            assert_eq!((*sig, minor), (IMPORTS_1_9[i - 61], 9), "import {}", i + 1);
            assert_eq!(import_since(sig.name), Some(9));
        }
        for (i, (a, _)) in imports().enumerate() {
            assert!(
                imports().skip(i + 1).all(|(b, _)| a.name != b.name),
                "{} twice",
                a.name
            );
        }
        let earlier: std::vec::Vec<u8> = op::ALL
            .iter()
            .chain(&op::ADDED_1_1)
            .chain(&op::ADDED_1_5)
            .chain(&op::ADDED_1_6)
            .chain(&op::ADDED_1_8)
            .map(|o| o.code)
            .chain(op::RESERVED)
            .chain([op::END])
            .collect();
        assert_eq!(
            op::ADDED_1_9.map(|o| (o.code, o.name)),
            [
                (0x15, "BEND"),
                (0x16, "SPARKS"),
                (0x17, "TRAIL"),
                (0x18, "TOON"),
                (0x19, "FOCUS"),
                (0x1A, "RIM"),
                (0x1B, "AIR"),
                (0x1C, "WATER"),
                (0x1D, "MANY"),
                (0x1E, "MATTER"),
                (0x1F, "CUT"),
                (0x20, "MIRROR"),
                (0x21, "FAR"),
                (0x22, "SHEER"),
                (0x23, "WIND"),
                (0x24, "CLOUDS"),
                (0x25, "PICTURE")
            ]
        );
        for code in [
            op::BEND,
            op::SPARKS,
            op::TRAIL,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::WATER,
            op::MANY,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::PICTURE,
        ] {
            assert!(!earlier.contains(&code));
        }
        assert_eq!(event::name_any(26), None);
        assert_eq!(cap::name_any(9), None);
    }

    /// SPEC-L.6.2, SPEC-L.6.3: `dl_toon` reads 48 bytes (`bands` and
    /// eleven `f32`), a `TOON` is 46 with its opcode (`bands` a byte), and
    /// the limits are the spec's.
    #[test]
    fn spec_l_6_2_toon_signature_and_sizes() {
        let s = &IMPORTS_1_9[4];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            ("dl_toon", &[I32][..], Some(I32), "ptr: i32")
        );
        assert_eq!(m3::TOON_ARG_BYTES, 4 + 11 * 4);
        assert_eq!(m3::TOON_BYTES, 1 + 1 + 11 * 4);
        assert_eq!(m3::MAX_BANDS, 4);
        assert_eq!(
            m3::TOON_RANGES,
            [
                (0.0, 0.25),
                (0.0, 2.0),
                (0.0, 1.0),
                (0.0, 4.0),
                (0.0, 1.0),
                (0.001, 1.0),
                (0.0, 180.0)
            ]
        );
        assert_eq!(op::TOON, 0x18);
        assert_eq!(op::ADDED_1_9[3].bytes, "46");
    }

    /// SPEC-L.8.2, SPEC-L.8.3: `dl_focus` reads 20 bytes (four `f32` and
    /// `size`), a `FOCUS` is 18 with its opcode (`size` a byte), and the
    /// limits are the spec's.
    #[test]
    fn spec_l_8_2_focus_signature_and_sizes() {
        let s = &IMPORTS_1_9[5];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            ("dl_focus", &[I32][..], Some(I32), "ptr: i32")
        );
        assert_eq!(m3::FOCUS_ARG_BYTES, 4 * 4 + 4);
        assert_eq!(m3::FOCUS_BYTES, 1 + 4 * 4 + 1);
        assert_eq!(
            m3::FOCUS_RANGES,
            [
                (0.0, 1_000_000.0),
                (0.0, 1_000_000.0),
                (0.001, 1_000_000.0),
                (0.0, 1.0)
            ]
        );
        assert_eq!(m3::FOCUS_SIZES, (1, 4));
        assert_eq!(op::FOCUS, 0x19);
        assert_eq!(op::ADDED_1_9[4].bytes, "18");
    }

    /// SPEC-L.10.2, SPEC-L.10.3: `dl_rim` reads 12 bytes (`image` and two
    /// `f32`), a `RIM` is 11 with its opcode (`image` two bytes), and the
    /// limits are the spec's.
    #[test]
    fn spec_l_10_2_rim_signature_and_sizes() {
        let s = &IMPORTS_1_9[6];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            ("dl_rim", &[I32][..], Some(I32), "ptr: i32")
        );
        assert_eq!(m3::RIM_ARG_BYTES, 4 + 2 * 4);
        assert_eq!(m3::RIM_BYTES, 1 + 2 + 2 * 4);
        assert_eq!(m3::RIM_RANGES, [(0.0, 16.0), (0.01, 1.0)]);
        assert_eq!(m3::MAX_RIMS, 64);
        assert_eq!(op::RIM, 0x1A);
        assert_eq!(op::ADDED_1_9[5].bytes, "11");
    }

    /// SPEC-L.12.2, SPEC-L.12.3: `dl_air` reads 8 bytes (two `f32`), an
    /// `AIR` is 9 with its opcode, and the limits are the spec's.
    #[test]
    fn spec_l_12_2_air_signature_and_sizes() {
        let s = &IMPORTS_1_9[7];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            ("dl_air", &[I32][..], Some(I32), "ptr: i32")
        );
        assert_eq!(m3::AIR_ARG_BYTES, 2 * 4);
        assert_eq!(m3::AIR_BYTES, 1 + 2 * 4);
        assert_eq!(
            m3::AIR_RANGES,
            [(-1_048_576.0, 1_048_576.0), (0.001, 1_048_576.0)]
        );
        assert_eq!(op::AIR, 0x1B);
        assert_eq!(op::ADDED_1_9[6].bytes, "9");
    }

    /// SPEC-L.14.2, SPEC-L.14.3: `dl_water` reads 128 bytes (a matrix, a
    /// colour, the time and four waves of four `f32`), a `WATER` is 133
    /// with its opcode and the model's id, and the limits are the spec's.
    #[test]
    fn spec_l_14_2_water_signature_and_sizes() {
        let s = &IMPORTS_1_9[8];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_water",
                &[I32, I32][..],
                Some(I32),
                "model: i32, ptr: i32"
            )
        );
        assert_eq!(m3::WATER_ARG_BYTES, (12 + 3 + 1 + 16) * 4);
        assert_eq!(m3::WATER_BYTES, 1 + 4 + m3::WATER_ARG_BYTES);
        assert_eq!(m3::MAX_WATERS, 16);
        assert_eq!(
            m3::WAVE_RANGES,
            [
                (-1000.0, 1000.0),
                (0.01, 100_000.0),
                (0.0, 1000.0),
                (-100_000.0, 100_000.0)
            ]
        );
        assert_eq!(m3::MAX_WATER_COLOUR, 4.0);
        assert_eq!(op::WATER, 0x1C);
        assert_eq!(op::ADDED_1_9[7].bytes, "133");
    }

    /// SPEC-L.16.2, SPEC-L.16.3: `dl_many` reads 12 bytes and 60 an
    /// instance, a `MANY` is 14 and 60 an instance with its opcode, and the
    /// limits are the spec's.
    #[test]
    fn spec_l_16_2_many_signature_and_sizes() {
        let s = &IMPORTS_1_9[9];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_many",
                &[I32, I32, I32][..],
                Some(I32),
                "model: i32, ptr: i32, count: i32"
            )
        );
        assert_eq!(m3::INSTANCE_BYTES, (12 + 3) * 4);
        assert_eq!(m3::many_arg_bytes(2), 12 + 120);
        assert_eq!(m3::many_bytes(2), 1 + 4 + 2 + 4 + 1 + 2 + 120);
        assert_eq!((m3::MAX_INSTANCES, m3::MAX_LIST_INSTANCES), (4096, 65_536));
        assert_eq!((m3::UNLINED, m3::MANY_KNOWN), (8, 15));
        assert_eq!(op::MANY, 0x1D);
        assert_eq!(op::ADDED_1_9[8].bytes, "14 + 60 · count");
    }

    /// SPEC-L.18.2, SPEC-L.18.3: `dl_matter` reads 12 bytes, a `MATTER` is
    /// 9 with its opcode, and the limits are the spec's.
    #[test]
    fn spec_l_18_2_matter_signature_and_sizes() {
        let s = &IMPORTS_1_9[10];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            ("dl_matter", &[I32][..], Some(I32), "ptr: i32")
        );
        assert_eq!(m3::MATTER_ARG_BYTES, 3 * 4);
        assert_eq!(m3::MATTER_BYTES, 1 + 2 + 2 + 4);
        assert_eq!((m3::MAX_MATTERS, m3::MAX_GLOW), (64, 64.0));
        assert_eq!(op::MATTER, 0x1E);
        assert_eq!(op::ADDED_1_9[9].bytes, "9");
    }

    /// SPEC-L.20.2, SPEC-L.20.3: `dl_cut` takes the image and the edge and
    /// reads no memory, a `CUT` is 7 bytes with its opcode, and the limits
    /// are the spec's.
    #[test]
    fn spec_l_20_2_cut_signature_and_sizes() {
        let s = &IMPORTS_1_9[11];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_cut",
                &[I32, F32][..],
                Some(I32),
                "image: i32, edge: f32"
            )
        );
        assert_eq!(m3::CUT_BYTES, 1 + 2 + 4);
        assert_eq!((m3::MAX_CUTS, m3::CUT_EDGE), (64, (0.01, 1.0)));
        assert_eq!(op::CUT, 0x1F);
        assert_eq!(op::ADDED_1_9[10].bytes, "7");
    }

    /// SPEC-L.22.2, SPEC-L.22.3: `dl_mirror` takes the height and the
    /// ripple and reads no memory, a `MIRROR` is 9 bytes with its opcode,
    /// and the limits are the spec's.
    #[test]
    fn spec_l_22_2_mirror_signature_and_sizes() {
        let s = &IMPORTS_1_9[12];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_mirror",
                &[F32, F32][..],
                Some(I32),
                "height: f32, ripple: f32"
            )
        );
        assert_eq!(m3::MIRROR_BYTES, 1 + 4 + 4);
        assert_eq!((m3::MAX_MIRROR_HEIGHT, m3::MAX_RIPPLE), (1_048_576.0, 64.0));
        assert_eq!(op::MIRROR, 0x20);
        assert_eq!(op::ADDED_1_9[11].bytes, "9");
    }

    /// SPEC-L.24.2, SPEC-L.24.3: `dl_far` takes the map's middle, radius
    /// and reach and reads no memory, and a `FAR` is 21 bytes with its
    /// opcode.
    #[test]
    fn spec_l_24_2_far_signature_and_sizes() {
        let s = &IMPORTS_1_9[13];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_far",
                &[F32, F32, F32, F32, F32][..],
                Some(I32),
                "x: f32, y: f32, z: f32, radius: f32, reach: f32"
            )
        );
        assert_eq!(m3::FAR_BYTES, 1 + 5 * 4);
        assert_eq!(op::FAR, 0x21);
        assert_eq!(op::ADDED_1_9[12].bytes, "21");
    }

    /// SPEC-L.26.2, SPEC-L.26.3: `dl_sheer` takes the image and the amount
    /// and reads no memory, a `SHEER` is 7 bytes with its opcode, and the
    /// limits are the spec's.
    #[test]
    fn spec_l_26_2_sheer_signature_and_sizes() {
        let s = &IMPORTS_1_9[14];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_sheer",
                &[I32, F32][..],
                Some(I32),
                "image: i32, amount: f32"
            )
        );
        assert_eq!(m3::SHEER_BYTES, 1 + 2 + 4);
        assert_eq!((m3::MAX_SHEERS, m3::MAX_SHEER), (64, 4.0));
        assert_eq!(op::SHEER, 0x22);
        assert_eq!(op::ADDED_1_9[13].bytes, "7");
    }

    /// SPEC-L.28.2, SPEC-L.28.3: `dl_wind` takes the image, the wind along
    /// x and z and the phase and reads no memory, a `WIND` is 15 bytes
    /// with its opcode, and the limits are the spec's.
    #[test]
    fn spec_l_28_2_wind_signature_and_sizes() {
        let s = &IMPORTS_1_9[15];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_wind",
                &[I32, F32, F32, F32][..],
                Some(I32),
                "image: i32, x: f32, z: f32, phase: f32"
            )
        );
        assert_eq!(m3::WIND_BYTES, 1 + 2 + 3 * 4);
        assert_eq!((m3::MAX_WINDS, m3::MAX_WIND), (64, 1.0));
        assert_eq!(m3::MAX_PHASE, 6.283_185_5);
        assert_eq!(op::WIND, 0x23);
        assert_eq!(op::ADDED_1_9[14].bytes, "15");
    }

    /// SPEC-L.30.2, SPEC-L.30.3: `dl_clouds` takes the image and four
    /// numbers and reads no memory, a `CLOUDS` is 19 bytes with its
    /// opcode, and the limits are the spec's.
    #[test]
    fn spec_l_30_2_clouds_signature_and_sizes() {
        let s = &IMPORTS_1_9[16];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_clouds",
                &[I32, F32, F32, F32, F32][..],
                Some(I32),
                "image: i32, scale: f32, x: f32, z: f32, strength: f32"
            )
        );
        assert_eq!(m3::CLOUDS_BYTES, 1 + 2 + 4 * 4);
        assert_eq!(m3::CLOUD_SCALE, (0.01, 1_048_576.0));
        assert_eq!(op::CLOUDS, 0x24);
        assert_eq!(op::ADDED_1_9[15].bytes, "19");
    }

    /// SPEC-L.32.1: `res_read` takes the file, where in it, where to and how
    /// much, and is the seventy-ninth import.
    #[test]
    fn spec_l_32_1_res_read_signature() {
        let s = &IMPORTS_1_9[17];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "res_read",
                &[I32, I32, I32, I32][..],
                Some(I32),
                "id: i32, at: i32, dst_ptr: i32, max: i32"
            )
        );
        assert_eq!(imports().position(|(s, _)| s.name == "res_read"), Some(78));
    }

    /// SPEC-M.4.1: `res_ready` takes the resource, and is the eighty-third
    /// import, of ABI 1.10.
    #[test]
    fn spec_m_4_1_res_ready_signature() {
        let s = &IMPORTS_1_10[2];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            ("res_ready", &[I32][..], Some(I32), "id: i32")
        );
        let at = imports().position(|(s, minor)| s.name == "res_ready" && minor == 10);
        assert_eq!(at, Some(82));
    }

    /// SPEC-L.34.1, SPEC-L.34.3: `dl_picture` takes what `dl_sprite` does
    /// with a colour in place of the flags, is the eightieth import, and
    /// its op is 31 bytes.
    #[test]
    fn spec_l_34_1_dl_picture_signature() {
        let s = &IMPORTS_1_9[18];
        assert_eq!(
            (s.name, s.params, s.result, s.args),
            (
                "dl_picture",
                IMPORTS_1_1[0].params,
                Some(I32),
                "x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, tint: i32"
            )
        );
        assert_eq!(IMPORTS_1_1[0].name, "dl_sprite");
        assert_eq!(
            imports().position(|(s, _)| s.name == "dl_picture"),
            Some(79)
        );
        assert!(imports().count() >= 80);
        let d = op::ADDED_1_9[16];
        assert_eq!((d.code, d.name, d.bytes), (op::PICTURE, "PICTURE", "31"));
        assert_eq!(1 + 4 * 4 + 5 * 2 + 4, 31);
    }

    /// SPEC-L.2.1, SPEC-L.2.2, SPEC-L.2.4: the two imports' signatures,
    /// and the sizes: a skinned model's header 12 bytes and vertex 44 (a
    /// model's 36, four joints and four weights), what `dl_bend` reads 72
    /// and 48 a joint, and a `BEND` 74 and 48 a joint with its opcode.
    #[test]
    fn spec_l_2_1_skin_and_bend_signatures() {
        let got: std::vec::Vec<_> = IMPORTS_1_9[..2]
            .iter()
            .map(|s| (s.name, s.params, s.result, s.args))
            .collect();
        assert_eq!(
            got,
            [
                ("m3_skin", &[I32, I32][..], Some(I32), "ptr: i32, len: i32"),
                (
                    "dl_bend",
                    &[I32, I32, I32][..],
                    Some(I32),
                    "model: i32, ptr: i32, joints: i32"
                ),
            ]
        );
        assert_eq!(
            (m3::SKIN_HEADER_BYTES, m3::SKIN_VERTEX_BYTES),
            (12, m3::VERTEX_BYTES + 8)
        );
        assert!(m3::SKIN_VERTEX_FIELDS.starts_with(m3::VERTEX_FIELDS));
        assert_eq!(m3::MAX_SKIN_BYTES, 12 + 44 * 65_536 + 6_000_000);
        assert_eq!(
            (m3::MAX_JOINTS, m3::WEIGHT_SUM, m3::JOINT_BYTES),
            (256, 255, 48)
        );
        assert_eq!((m3::MAX_BENDS, m3::MAX_LIST_JOINTS), (1024, 65_536));
        assert_eq!(m3::bend_arg_bytes(1), m3::MESH_ARG_BYTES + 48);
        // The opcode, model, matrix, image, tint, gloss, flags and joints.
        let head = 1 + 4 + 48 + 2 + 12 + 4 + 1 + 2;
        for j in [1, 2, 256] {
            assert_eq!(m3::bend_bytes(j), head + 48 * j);
        }
        assert_eq!(m3::bend_bytes(256), 12_362);
        assert_eq!(op::ADDED_1_9[0].bytes, "74 + 48 · joints");
    }

    /// SPEC-L.4.1, SPEC-L.4.2, SPEC-L.4.4: `dl_sparks` and `dl_trail`, and
    /// the sizes: what `dl_sparks` reads 24 and 24 a spark, a `SPARKS` 19
    /// and 24 a spark with its opcode; what `dl_trail` reads 20 and 20 a
    /// point, a `TRAIL` 18 and 20 a point; the limits, and `ADDITIVE` the
    /// only flag, as a `GLASS` has it.
    #[test]
    fn spec_l_4_1_sparks_and_trail_signatures() {
        let got: std::vec::Vec<_> = IMPORTS_1_9[2..4]
            .iter()
            .map(|s| (s.name, s.params, s.result, s.args))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "dl_sparks",
                    &[I32, I32][..],
                    Some(I32),
                    "ptr: i32, count: i32"
                ),
                (
                    "dl_trail",
                    &[I32, I32][..],
                    Some(I32),
                    "ptr: i32, count: i32"
                ),
            ]
        );
        // image: i32, tint[3]: f32, cells: i32, flags: i32.
        assert_eq!(m3::SPARKS_HEADER_BYTES, 4 + 12 + 4 + 4);
        // x, y, z, size: f32; six bytes; turn: u16.
        assert_eq!(m3::SPARK_BYTES, 16 + 6 + 2);
        assert_eq!(m3::sparks_arg_bytes(3), 24 + 72);
        // The opcode, image, tint, cells, flags and count.
        let head = 1 + 2 + 12 + 1 + 1 + 2;
        for n in [1, 2, 16_384] {
            assert_eq!(m3::sparks_bytes(n), head + 24 * n);
        }
        // image: i32, tint[3]: f32, flags: i32; x, y, z, width: f32; four bytes.
        assert_eq!(
            (m3::TRAIL_HEADER_BYTES, m3::TRAIL_POINT_BYTES),
            (4 + 12 + 4, 16 + 4)
        );
        assert_eq!(m3::trail_arg_bytes(2), 60);
        // The opcode, image, tint, flags and count.
        let head = 1 + 2 + 12 + 1 + 2;
        for n in [2, 256] {
            assert_eq!(m3::trail_bytes(n), head + 20 * n);
        }
        assert_eq!(
            (m3::MAX_SPARKS, m3::MAX_LIST_SPARKS, m3::MAX_CELLS),
            (16_384, 65_536, 16)
        );
        assert_eq!(m3::TRAIL_POINTS, (2, 256));
        assert_eq!(m3::SPARKS_KNOWN, m3::ADDITIVE);
        assert_eq!(m3::ADDITIVE, 2);
        assert_eq!(op::ADDED_1_9[1].bytes, "19 + 24 · count");
        assert_eq!(op::ADDED_1_9[2].bytes, "18 + 20 · count");
        assert!(op::ADDED_1_9[1].fields.ends_with(m3::SPARK_FIELDS));
        assert!(op::ADDED_1_9[2].fields.ends_with(m3::TRAIL_POINT_FIELDS));
    }
}
