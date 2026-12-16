//! Sealed text (SPEC appendix K, ABI 1.8): the page's side of it.
//!
//! The runtime never has a text. It holds a sealed page to the order and
//! the errors of SPEC-K.2.3 to SPEC-K.2.12 with a mirror of what the
//! client has told the instance: the handles of its letters and talks
//! (SPEC-K.2.2), the pairs of width and look each letter was measured with
//! and the heights the answers carried (SPEC-K.2.4), the nodes
//! `sem_letter` bound in the frame and the client's boxes in the list.
//! Opening, laying out, measuring, sealing and drawing are the client's,
//! in the process with the window (SPEC-K.2.13): the requests go to it
//! through [`crate::Runtime::take_msg_requests`] like those of bilaga J.
//!
//! The mirror is for the page's errors only. A client that runs the page
//! in a process of its own keeps its own store and tries everything again
//! (`vy-sealed`); what a page takes over here can make it ask, never see.

use crate::host::{slice, with_host, with_memory, Fault, Host, IdGrant, MsgKind, MsgRequest};
use std::collections::{BTreeMap, BTreeSet};
use vy_abi::{err, msg, role, sealed};
use wasmtime::{Caller, Linker};

/// Whether a page's text is sealed (SPEC-K.2.1), as the client says when
/// it loads the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sealing {
    /// Neither the page nor its origin: bilaga J as it stands.
    #[default]
    Plain,
    /// A sealed page has run at the origin (SPEC-9.5.7) and this one does
    /// not ask for `sealed`: no plain text for it (`b = E_DENIED` from
    /// `msg_open`, and from `msg_seal` with text), and none of bilaga K.
    Origin,
    /// The page's manifest has `abi` 1.8 or later and asks for
    /// `messaging` with `sealed` (SPEC-8.2.7): no plain text, and the
    /// imports of bilaga K once `messaging` is granted.
    Page,
}

/// One of the client's boxes in the page's last list (SPEC-K.2.8,
/// SPEC-K.2.9), as the page laid it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SealedBox {
    /// The compose box of a talk.
    Compose(vy_dl::Compose),
    /// The search box.
    Find(vy_dl::Find),
}

impl SealedBox {
    /// The `textbox` node it is bound to.
    pub fn node(&self) -> i32 {
        match self {
            SealedBox::Compose(c) => c.node as i32,
            SealedBox::Find(f) => f.node as i32,
        }
    }

    /// Its box: left, top, width, height.
    pub fn rect(&self) -> [f32; 4] {
        match self {
            SealedBox::Compose(c) => [c.x, c.y, c.w, c.h],
            SealedBox::Find(f) => [f.x, f.y, f.w, f.h],
        }
    }

    /// Whether the point `(x, y)`, in logical pixels, is in it.
    pub fn holds(&self, x: f32, y: f32) -> bool {
        let [bx, by, bw, bh] = self.rect();
        x >= bx && y >= by && x < bx + bw && y < by + bh
    }
}

/// What a request waiting for its answer asked, where the answer is more
/// than bytes for the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Plain text from a sealed page or origin: answered `E_DENIED`
    /// whatever the client says (SPEC-K.2.1).
    Refuse,
    /// `msg_hold`: the answer may carry a letter's handle; it waits for
    /// the next frame (SPEC-K.2.14).
    Hold,
    /// `msg_measure`: answered as `MSG_SIZE`, at the next frame.
    Measure { letter: i32, width: i32, look: u8 },
    /// `msg_talk`: the answer carries a talk's handle.
    Talk,
    /// `msg_forward`: the answer carries a letter's handle.
    Forward,
}

/// A pair a letter was asked to be measured with, and its height × 100
/// once an answer has been delivered.
#[derive(Clone, Copy, Debug)]
struct Pair {
    width: i32,
    look: u8,
    height: Option<i32>,
}

/// What the instance has been told of its sealed text: never a text.
#[derive(Default)]
pub(crate) struct Mirror {
    letters: BTreeMap<i32, Vec<Pair>>,
    talks: BTreeSet<i32>,
    pub(crate) asked: BTreeMap<i32, Asked>,
    /// The nodes `sem_letter` bound in the frame, and their letters.
    pub(crate) sem_letters: Vec<(i32, i32)>,
    /// The client's boxes in the list being drawn.
    pub(crate) boxes: Vec<SealedBox>,
}

impl Mirror {
    /// A new frame: its tree and its list are new.
    pub(crate) fn new_frame(&mut self) {
        self.sem_letters.clear();
        self.boxes.clear();
    }

    /// The request `id` is plain text for a sealed page or origin.
    pub(crate) fn refuse(&mut self, id: i32) {
        self.asked.insert(id, Asked::Refuse);
    }

    pub(crate) fn is_letter(&self, h: i32) -> bool {
        self.letters.contains_key(&h)
    }

    pub(crate) fn is_talk(&self, h: i32) -> bool {
        self.talks.contains(&h)
    }

    /// A handle for a letter, as an answer laid it.
    pub(crate) fn letter(&mut self, h: i32) {
        if h > 0 && !self.talks.contains(&h) {
            self.letters.entry(h).or_default();
        }
    }

    /// A handle for a talk.
    pub(crate) fn talk(&mut self, h: i32) {
        if h > 0 && !self.letters.contains_key(&h) {
            self.talks.insert(h);
        }
    }

    /// The height × 100 letter `h` has at `width` in `look`, once its
    /// `MSG_SIZE` has been delivered.
    fn height(&self, h: i32, width: i32, look: u8) -> Option<i32> {
        self.letters
            .get(&h)?
            .iter()
            .find(|p| p.width == width && p.look == look)?
            .height
    }

    /// The answer to a measure of `letter` was delivered.
    pub(crate) fn measured(&mut self, letter: i32, width: i32, look: u8, height: i32) {
        if let Some(p) = self
            .letters
            .get_mut(&letter)
            .and_then(|ps| ps.iter_mut().find(|p| p.width == width && p.look == look))
        {
            p.height = Some(height);
        }
    }

    /// `msg_drop`: the handle is gone, and its number is not used again.
    fn drop_handle(&mut self, h: i32) -> bool {
        self.letters.remove(&h).is_some() || self.talks.remove(&h)
    }
}

/// The width a letter is laid out at for `w` (SPEC-K.2.4): a finite
/// number from 192 to 16 384, rounded down to a multiple of 64.
pub(crate) fn width_of(w: f32) -> Option<i32> {
    if !w.is_finite() || !(sealed::MIN_WIDTH..=sealed::MAX_WIDTH).contains(&w) {
        return None;
    }
    Some((w as i32 / sealed::WIDTH_STEP) * sealed::WIDTH_STEP)
}

/// `look` as a page gives it, if it is one of the four fixed looks.
fn look_of(look: i32) -> Option<u8> {
    u8::try_from(look)
        .ok()
        .filter(|l| usize::from(*l) < sealed::LOOK_SIZES.len())
}

/// Whether what `msg_seal` read asks to seal text (art 0) rather than the
/// page's data: the art follows the recipient (SPEC-J.2.3).
pub(crate) fn seals_text(bytes: &[u8]) -> bool {
    crate::host::recipient_rest(bytes).and_then(|r| r.first()) == Some(&msg::ART_TEXT)
}

/// The letter's handle in the answer to `msg_hold` (SPEC-K.2.3), when its
/// art is text: after the session (16), the state (1), the ID service's
/// host with its length, the account (16), the name with its length and
/// the sender's device (16) comes the art, then the handle.
pub(crate) fn held_handle(bytes: &[u8]) -> Option<i32> {
    let host = usize::from(*bytes.get(17)?);
    let name = usize::from(*bytes.get(18 + host + 16)?);
    let art = 18 + host + 16 + 1 + name + 16;
    if *bytes.get(art)? != msg::ART_TEXT {
        return None;
    }
    let h = bytes.get(art + 1..art + 5)?;
    Some(i32::from_le_bytes([h[0], h[1], h[2], h[3]]))
}

/// The handle at `at` in an answer, four bytes: a talk's in the answer to
/// `msg_talk` (0), the sent letter's in `MSG_SENT` and the answer to
/// `msg_forward` (16).
pub(crate) fn handle_at(bytes: &[u8], at: usize) -> Option<i32> {
    let h = bytes.get(at..at + 4)?;
    Some(i32::from_le_bytes([h[0], h[1], h[2], h[3]]))
}

/// `E_DENIED` unless the page is sealed and has `messaging` (SPEC-K.2.1).
fn sealed_page(host: &Host) -> Result<(), Fault> {
    if host.sealing == Sealing::Page && host.msg_grant == IdGrant::On {
        Ok(())
    } else {
        Err(Fault::Code(err::E_DENIED))
    }
}

/// `E_RATE` past the limits of SPEC-J.2.6, for bilaga J and K together
/// (SPEC-K.2.14).
fn admit(host: &mut Host) -> Result<(), Fault> {
    let now = host.clock_ms;
    while host.msg_times.front().is_some_and(|at| now - at >= 60_000) {
        host.msg_times.pop_front();
    }
    if host.msg_waiting.len() >= msg::MAX_PENDING as usize
        || host.msg_times.len() >= msg::MAX_REQUESTS_PER_MINUTE as usize
        || host.msg_last == i32::MAX
    {
        return Err(Fault::Code(err::E_RATE));
    }
    Ok(())
}

/// The instance had an unused press within 1 s (SPEC-J.2.2).
fn pressed(host: &Host) -> bool {
    host.msg_press_ms
        .is_some_and(|at| host.clock_ms - at <= crate::GESTURE_WINDOW_MS)
}

/// Give the request an id and pass it on.
fn ask(host: &mut Host, kind: MsgKind, bytes: Vec<u8>, asked: Option<Asked>) -> i32 {
    let pressed = pressed(host);
    host.msg_last += 1;
    let id = host.msg_last;
    host.msg_waiting.push(id);
    host.msg_times.push_back(host.clock_ms);
    if let Some(asked) = asked {
        host.mirror.asked.insert(id, asked);
    }
    host.msg_requests.push(MsgRequest {
        id,
        kind,
        bytes,
        pressed,
    });
    id
}

/// A call that is no request (`msg_copy`, `msg_drop`): id 0, no answer.
fn tell(host: &mut Host, kind: MsgKind, handle: i32) {
    host.msg_requests.push(MsgRequest {
        id: 0,
        kind,
        bytes: handle.to_le_bytes().to_vec(),
        pressed: false,
    });
}

fn finite(v: &[f32]) -> bool {
    v.iter().all(|v| v.is_finite())
}

/// A compose or search box is at least 16 a side (SPEC-K.2.8), and its
/// node is a `textbox` the frame has registered.
fn box_ok(host: &Host, node: i32, w: f32, h: f32) -> bool {
    finite(&[w, h])
        && w >= sealed::MIN_BOX
        && h >= sealed::MIN_BOX
        && host
            .sem
            .iter()
            .any(|n| n.id == node && n.role == role::TEXTBOX)
}

/// The ten imports of bilaga K (SPEC-K.2.3 to SPEC-K.2.12).
pub(crate) fn link(linker: &mut Linker<Host>, m: &str) -> wasmtime::Result<()> {
    linker.func_wrap(
        m,
        "msg_hold",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |data, host| {
                let result = (|| {
                    sealed_page(host)?;
                    if len < 1 {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    let bytes = slice(data, ptr, len, "envelope", msg::MAX_ENVELOPE as u32)?;
                    admit(host)?;
                    host.charge(bytes.len());
                    Ok(ask(host, MsgKind::Hold, bytes.to_vec(), Some(Asked::Hold)))
                })();
                result.unwrap_or_else(|f| host.refuse("msg_hold", &f))
            })
        },
    )?;
    linker.func_wrap(
        m,
        "msg_measure",
        |mut c: Caller<'_, Host>, letter: i32, w: f32, look: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let result = (|| {
                    sealed_page(host)?;
                    let (Some(width), Some(look), true) =
                        (width_of(w), look_of(look), host.mirror.is_letter(letter))
                    else {
                        return Err(Fault::Code(err::E_ARG));
                    };
                    let pairs = host.mirror.letters.get(&letter).map_or(&[][..], |p| p);
                    let known = pairs.iter().any(|p| p.width == width && p.look == look);
                    if !known && pairs.len() >= sealed::MAX_PAIRS {
                        return Err(Fault::Code(err::E_QUOTA));
                    }
                    admit(host)?;
                    if !known {
                        if let Some(pairs) = host.mirror.letters.get_mut(&letter) {
                            pairs.push(Pair {
                                width,
                                look,
                                height: None,
                            });
                        }
                    }
                    let mut bytes = letter.to_le_bytes().to_vec();
                    bytes.extend_from_slice(&width.to_le_bytes());
                    bytes.push(look);
                    let asked = Asked::Measure {
                        letter,
                        width,
                        look,
                    };
                    Ok(ask(host, MsgKind::Measure, bytes, Some(asked)))
                })();
                result.unwrap_or_else(|f| host.refuse("msg_measure", &f))
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_letter",
        |mut c: Caller<'_, Host>,
         letter: i32,
         x: f32,
         y: f32,
         w: f32,
         look: i32,
         color: i32,
         flags: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let before = host.dl.bytes().len();
                let result = (|| {
                    if !host.dl.is_open() {
                        return Err(Fault::Code(err::E_DL_STATE));
                    }
                    if !host.dl.has_room(vy_dl::LETTER_BYTES) {
                        return Err(Fault::Code(err::E_DL_FULL));
                    }
                    sealed_page(host)?;
                    let measured = match (width_of(w), look_of(look)) {
                        (Some(width), Some(look)) => host
                            .mirror
                            .height(letter, width, look)
                            .map(|h| (width, look, h)),
                        _ => None,
                    };
                    let Some((width, look, height)) = measured else {
                        return Err(Fault::Code(err::E_ARG));
                    };
                    if !finite(&[x, y]) || flags & !sealed::FLAG_SELECT != 0 {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    host.dl.letter(&vy_dl::Letter {
                        x,
                        y,
                        w: width as f32,
                        h: height as f32 / 100.0,
                        letter: letter as u32,
                        look,
                        color: color as u32,
                        flags: flags as u8,
                    })?;
                    Ok(())
                })();
                let code = match result {
                    Ok(()) => err::OK,
                    Err(f) => host.refuse("dl_letter", &f),
                };
                host.charge_draw(host.dl.bytes().len().saturating_sub(before));
                code
            })
        },
    )?;
    linker.func_wrap(
        m,
        "sem_letter",
        |mut c: Caller<'_, Host>, node: i32, letter: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let result = (|| {
                    sealed_page(host)?;
                    let fits = host.sem.iter().any(|n| {
                        n.id == node && matches!(n.role, role::TEXT | role::LISTITEM | role::CELL)
                    });
                    if !fits || !host.mirror.is_letter(letter) {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    host.mirror.sem_letters.retain(|(n, _)| *n != node);
                    host.mirror.sem_letters.push((node, letter));
                    Ok(())
                })();
                match result {
                    Ok(()) => err::OK,
                    Err(f) => host.refuse("sem_letter", &f),
                }
            })
        },
    )?;
    linker.func_wrap(
        m,
        "msg_talk",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |data, host| {
                let result = (|| {
                    sealed_page(host)?;
                    let bytes = slice(data, ptr, len, "recipient", sealed::MAX_TALK as u32)?;
                    if crate::host::recipient_rest(bytes) != Some(&[]) {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    admit(host)?;
                    host.charge(bytes.len());
                    Ok(ask(host, MsgKind::Talk, bytes.to_vec(), Some(Asked::Talk)))
                })();
                result.unwrap_or_else(|f| host.refuse("msg_talk", &f))
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_compose",
        |mut c: Caller<'_, Host>,
         talk: i32,
         node: i32,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         look: i32,
         color: i32,
         max: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let before = host.dl.bytes().len();
                let result = (|| {
                    if !host.dl.is_open() {
                        return Err(Fault::Code(err::E_DL_STATE));
                    }
                    if !host.dl.has_room(vy_dl::COMPOSE_BYTES) {
                        return Err(Fault::Code(err::E_DL_FULL));
                    }
                    sealed_page(host)?;
                    let look = look_of(look);
                    let ok = host.mirror.is_talk(talk)
                        && box_ok(host, node, w, h)
                        && (1..=msg::MAX_TEXT).contains(&max)
                        && !host.dl.has_boxes().0;
                    let (Some(look), true) = (look, ok) else {
                        return Err(Fault::Code(err::E_ARG));
                    };
                    let op = vy_dl::Compose {
                        x,
                        y,
                        w,
                        h,
                        talk: talk as u32,
                        node: node as u32,
                        look,
                        color: color as u32,
                        max: max as u32,
                    };
                    host.dl.compose(&op)?;
                    host.mirror.boxes.push(SealedBox::Compose(op));
                    Ok(())
                })();
                let code = match result {
                    Ok(()) => err::OK,
                    Err(f) => host.refuse("dl_compose", &f),
                };
                host.charge_draw(host.dl.bytes().len().saturating_sub(before));
                code
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_find",
        |mut c: Caller<'_, Host>,
         node: i32,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         look: i32,
         color: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let before = host.dl.bytes().len();
                let result = (|| {
                    if !host.dl.is_open() {
                        return Err(Fault::Code(err::E_DL_STATE));
                    }
                    if !host.dl.has_room(vy_dl::FIND_BYTES) {
                        return Err(Fault::Code(err::E_DL_FULL));
                    }
                    sealed_page(host)?;
                    let look = look_of(look);
                    let ok = box_ok(host, node, w, h) && !host.dl.has_boxes().1;
                    let (Some(look), true) = (look, ok) else {
                        return Err(Fault::Code(err::E_ARG));
                    };
                    let op = vy_dl::Find {
                        x,
                        y,
                        w,
                        h,
                        node: node as u32,
                        look,
                        color: color as u32,
                    };
                    host.dl.find(&op)?;
                    host.mirror.boxes.push(SealedBox::Find(op));
                    Ok(())
                })();
                let code = match result {
                    Ok(()) => err::OK,
                    Err(f) => host.refuse("dl_find", &f),
                };
                host.charge_draw(host.dl.bytes().len().saturating_sub(before));
                code
            })
        },
    )?;
    linker.func_wrap(
        m,
        "msg_forward",
        |mut c: Caller<'_, Host>, letter: i32, talk: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let result = (|| {
                    sealed_page(host)?;
                    if !host.mirror.is_letter(letter) || !host.mirror.is_talk(talk) {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    admit(host)?;
                    if !pressed(host) {
                        return Err(Fault::Code(err::E_GESTURE));
                    }
                    let mut bytes = letter.to_le_bytes().to_vec();
                    bytes.extend_from_slice(&talk.to_le_bytes());
                    let id = ask(host, MsgKind::Forward, bytes, Some(Asked::Forward));
                    // The press is used: the next question needs its own.
                    host.msg_press_ms = None;
                    Ok(id)
                })();
                result.unwrap_or_else(|f| host.refuse("msg_forward", &f))
            })
        },
    )?;
    linker.func_wrap(
        m,
        "msg_copy",
        |mut c: Caller<'_, Host>, letter: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let result = (|| {
                    sealed_page(host)?;
                    if !host.mirror.is_letter(letter) {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    if !host.recent_gesture() {
                        return Err(Fault::Code(err::E_GESTURE));
                    }
                    tell(host, MsgKind::Copy, letter);
                    Ok(())
                })();
                match result {
                    Ok(()) => err::OK,
                    Err(f) => host.refuse("msg_copy", &f),
                }
            })
        },
    )?;
    linker.func_wrap(
        m,
        "msg_drop",
        |mut c: Caller<'_, Host>, handle: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                let result = (|| {
                    sealed_page(host)?;
                    if !host.mirror.drop_handle(handle) {
                        return Err(Fault::Code(err::E_ARG));
                    }
                    host.mirror.sem_letters.retain(|(_, l)| *l != handle);
                    tell(host, MsgKind::Drop, handle);
                    Ok(())
                })();
                match result {
                    Ok(()) => err::OK,
                    Err(f) => host.refuse("msg_drop", &f),
                }
            })
        },
    )?;
    Ok(())
}
