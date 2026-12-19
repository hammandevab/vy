//! Brev in the window (SPEC appendix J): the requests of a page's
//! `msg_device`, `msg_seal` and `msg_open`, the user's answers, and the
//! wallet's.
//!
//! The tab process runs page code and has no key (SPEC-J.2.7): it passes
//! the page's bytes on, and nothing it says is taken for granted. Here,
//! in the process with the window, the manifest, the user's answer, the
//! form of the bytes, how many wait and how many came in the last minute
//! are tried again; a question is put only after a press this process
//! gave the page itself, to the tab that is shown, in a window with the
//! focus, while nothing else waits for the user; and the wallet seals and
//! opens only for the origin this process fetched the page from.

use super::{Shell, TabId, GESTURE_WINDOW_MS};
use crate::chrome;
use crate::grants::MESSAGING;
use crate::identity::Who;
use crate::ipc::{ToTab, ID_ASK, ID_OFF, ID_ON, MSG_DEVICE, MSG_OPEN, MSG_SEAL};
use vy_abi::{err, msg};
use vy_id::brev::{Peer, Refused};
use vy_id::wallet::{BrevAsk, Zeroizing};
use vy_runtime::MsgKind;
use vy_sealed::{Account, Input, Typed};

/// A request of Brev that has no answer yet (SPEC-J.2.5).
pub(super) struct MsgPending {
    /// The request's id, as the tab's runtime gave it.
    request: i32,
    /// `ipc::MSG_DEVICE`, `MSG_SEAL` or `MSG_OPEN`.
    kind: u8,
    /// What the page gave: a text is in it, so it is wiped when dropped.
    bytes: Zeroizing<Vec<u8>>,
    /// The ticket of the wallet's job, while the wallet has it.
    ticket: Option<u64>,
    /// The unused press of the user's the page had when it asked, if
    /// the client could have asked the user something then: what a
    /// question about a peer may be put on, once the wallet says one is
    /// needed (SPEC-J.2.3).
    press: Option<i64>,
    /// The user has said yes to the peer in the client's row.
    approved: bool,
    /// The text of a letter sent on after the user's yes, as the client
    /// shows it, and the account it was first from (SPEC-K.2.10,
    /// SPEC-K.2.16), until the wallet has sealed it.
    forward: Option<(Zeroizing<String>, Option<Account>)>,
}

/// The question of Brev a tab's page waits on (SPEC-11.3.11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MsgAsk {
    /// Nobody is logged in: log in and be asked, or say no.
    Login { request: i32 },
    /// May the site send and receive letters in this account's name?
    Messaging { request: i32, who: Who },
    /// May the page write to this account?
    Peer { request: i32, peer: Peer },
    /// May the client put this letter's text in the clipboard? No request:
    /// the page learns nothing of the answer (SPEC-K.2.11).
    Copy { letter: i32 },
    /// May the client send the letter first from `from` on to `to`?
    /// Asked every time (SPEC-K.2.10).
    Forward {
        request: i32,
        from: Account,
        to: Account,
        /// The account that sent it, for a forward the user got.
        via: Option<Account>,
    },
}

impl MsgAsk {
    fn request(&self) -> Option<i32> {
        match self {
            MsgAsk::Login { request }
            | MsgAsk::Messaging { request, .. }
            | MsgAsk::Peer { request, .. }
            | MsgAsk::Forward { request, .. } => Some(*request),
            MsgAsk::Copy { .. } => None,
        }
    }

    /// The question as the chrome shows it, for the site `host`, whose
    /// publisher DNS may not confirm (SPEC-J.2.1, SPEC-7.4.7), and whose
    /// page is `sealed` (SPEC-11.3.13).
    pub(super) fn question<'a>(
        &'a self,
        host: &'a str,
        unconfirmed: bool,
        sealed: bool,
    ) -> chrome::Ask<'a> {
        match self {
            MsgAsk::Login { .. } => chrome::Ask::MsgLogin { host, unconfirmed },
            MsgAsk::Messaging { who, .. } => chrome::Ask::Messaging {
                host,
                name: &who.name,
                service: &who.service,
                unconfirmed,
                sealed,
            },
            MsgAsk::Copy { .. } => chrome::Ask::Copy { host },
            MsgAsk::Forward { from, to, via, .. } => chrome::Ask::Forward {
                host,
                from: (&from.0, &from.1),
                to: (&to.0, &to.1),
                via: via.as_ref().map(|(n, s)| (n.as_str(), s.as_str())),
            },
            MsgAsk::Peer { peer, .. } => chrome::Ask::Peer {
                host,
                name: &peer.name,
                service: &peer.service,
                changed: peer.changed,
            },
        }
    }
}

/// The parts of what `msg_seal` reads (SPEC-J.2.3): to whom, the bundle
/// or the session's id, the letter's art and the text; `None` for bytes
/// of another form.
fn seal_parts(bytes: &[u8]) -> Option<(u8, &[u8], u8, &[u8])> {
    let (&to, rest) = bytes.split_first()?;
    let (recipient, rest) = match to {
        msg::TO_BUNDLE => {
            let (len, rest) = rest.split_first_chunk::<2>()?;
            let len = usize::from(u16::from_le_bytes(*len));
            rest.split_at_checked(len).filter(|_| len > 0)?
        }
        msg::TO_SESSION => rest.split_at_checked(msg::ID_LEN)?,
        _ => return None,
    };
    let (&art, rest) = rest.split_first()?;
    let (len, text) = rest.split_first_chunk::<4>()?;
    let len = u32::from_le_bytes(*len) as usize;
    let ok = matches!(art, msg::ART_TEXT | msg::ART_DATA);
    (ok && len == text.len() && len <= msg::MAX_TEXT as usize).then_some((to, recipient, art, text))
}

/// Whether `bytes` are of the form the import reads (SPEC-J.2.2 to
/// SPEC-J.2.4), as the runtime tried them before.
fn formed(kind: u8, bytes: &[u8]) -> bool {
    match kind {
        MSG_DEVICE => {
            (2..=1 + msg::MAX_CHALLENGE as usize).contains(&bytes.len())
                && matches!(bytes[0], msg::OP_PUBLISH | msg::OP_PROVE)
        }
        MSG_SEAL => bytes.len() <= msg::MAX_SEAL as usize && seal_parts(bytes).is_some(),
        MSG_OPEN => (1..=msg::MAX_ENVELOPE as usize).contains(&bytes.len()),
        _ => false,
    }
}

/// To whom `msg_talk` asks for a talk (SPEC-K.2.7): a bundle or a
/// session's id, and nothing more.
fn talk_parts(bytes: &[u8]) -> Option<(u8, &[u8])> {
    let (&to, rest) = bytes.split_first()?;
    let ok = match to {
        msg::TO_BUNDLE => rest
            .split_first_chunk::<2>()
            .is_some_and(|(n, r)| usize::from(u16::from_le_bytes(*n)) == r.len() && !r.is_empty()),
        msg::TO_SESSION => rest.len() == msg::ID_LEN,
        _ => false,
    };
    let at = if to == msg::TO_BUNDLE { 2 } else { 0 };
    ok.then(|| (to, &rest[at..]))
}

/// The device and the account of the wallet's answer to `msg_talk`.
fn talked(bytes: &[u8]) -> Option<([u8; 16], Account)> {
    let (device, rest) = bytes.split_first_chunk::<16>()?;
    let (&n, rest) = rest.split_first()?;
    let (service, name) = rest.split_at_checked(usize::from(n))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Some((*device, (text(name), text(service))))
}

/// The two handles of what `msg_forward` passes on: the letter's and the
/// talk's.
fn handles(bytes: &[u8]) -> (i32, i32) {
    let at = |i: usize| {
        let b = bytes.get(i..i + 4).and_then(|b| b.try_into().ok());
        i32::from_le_bytes(b.unwrap_or_default())
    };
    (at(0), at(4))
}

/// Whether `bytes` are what the sealed import `kind` passes on, as the
/// runtime tried them (SPEC-K.2.3 to SPEC-K.2.12, SPEC-K.2.13).
fn sealed_formed(kind: u8, bytes: &[u8]) -> bool {
    match MsgKind::from_code(kind) {
        Some(MsgKind::Hold) => formed(MSG_OPEN, bytes),
        Some(MsgKind::Measure) => bytes.len() == 9,
        Some(MsgKind::Talk) => talk_parts(bytes).is_some(),
        Some(MsgKind::Forward) => bytes.len() == 8,
        _ => false,
    }
}

/// The client's pixels for what tab's last list draws of sealed text,
/// with the caret where focus is (SPEC-K.3.1, SPEC-K.3.2): the page is
/// drawn again without being called.
pub(super) fn sealed_redraw(tab: &mut super::Tab) {
    let Some(s) = tab.sealed.as_mut() else {
        return;
    };
    s.set_scale(tab.sent_size.2);
    // The same bits as the keys take (granskning 0116, fynd 4).
    let focus = tab.focus.map(|f| f as u32);
    tab.images.set_sealed(s.pixels_of(&tab.display_list, focus));
    tab.rendered = None;
}

/// The code a page is told for why the wallet gave it no bytes.
fn code_of(why: &Refused) -> i32 {
    match why {
        Refused::Denied | Refused::Yes(_) => err::E_DENIED,
        Refused::Arg => err::E_ARG,
        Refused::Expired => err::E_NET,
    }
}

impl Shell {
    /// What a page whose answers are kept under `scope`, and which may
    /// be granted `grantable`, may ask of Brev (SPEC-J.2.1): nothing when
    /// it does not ask for `messaging` or may not be granted it, or the
    /// user has said no; everything when the account logged in has said
    /// yes; else `msg_device` after a question.
    pub(super) fn msg_state_of(&self, scope: Option<&str>, grantable: &[&'static str]) -> u8 {
        let Some(scope) = scope.filter(|_| grantable.contains(&MESSAGING)) else {
            return ID_OFF;
        };
        let account = self.who().map(|w| w.account);
        match self.grants.messaging(scope, account.as_ref()) {
            Some(false) => ID_OFF,
            Some(true) => ID_ON,
            None => ID_ASK,
        }
    }

    /// Decide anew what tab `id`'s page may ask of Brev and, when that
    /// changed, say so to its runtime and its badge; with `tell`, the
    /// page hears of `messaging` given or taken back as `CAPABILITY` 8
    /// (SPEC-J.2.1).
    fn refresh_messaging(&mut self, id: TabId, tell: bool) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let state = self.msg_state_of(tab.grant_scope.as_deref(), &tab.grantable);
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        if tab.msg_state == state {
            return;
        }
        let was_on = tab.msg_state == ID_ON;
        let is_on = state == ID_ON;
        tab.msg_state = state;
        if let Some(r) = tab.caps.iter_mut().find(|r| r.name == MESSAGING) {
            r.granted = is_on;
            r.ask = false;
        }
        if tab.running() {
            tab.send(&ToTab::Messaging {
                grant: state,
                tell: tell && was_on != is_on,
            });
            tab.tick_due = true;
        }
        self.frame_dirty = true;
    }

    /// True, and said in tab `index`'s log, when `text` is a letter's text
    /// the window put in the clipboard (`msg_copy`): no page of any origin
    /// gets such a text, by a paste, as its clipboard or from the input
    /// method (SPEC-K.2.11; granskning 0134, fynd 2 and 3, beslut 40). It
    /// would bring the text behind a handle into a page (SPEC-K.2.13).
    /// `what` says which.
    pub(super) fn letter_withheld(&mut self, index: usize, text: &str, what: &str) -> bool {
        if self.copied_letters.is_empty() || !self.copied_letters.contains(&letter_hash(text)) {
            return false;
        }
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.log(format!(
                "[host] {what}: not given to the page: a sealed letter the client copied"
            ));
        }
        true
    }

    /// [`Shell::letter_withheld`] for what the user pasted or their input
    /// method left in the active tab, which the client's row then says
    /// for [`WITHHELD_MS`] (`chrome::WITHHELD`; granskning 0135, fynd 3).
    pub(super) fn paste_withheld(&mut self, text: &str, what: &str) -> bool {
        let held = self.letter_withheld(self.active, text, what);
        if let Some(tab) = self.tabs.get(self.active).filter(|_| held) {
            self.withheld_ms = Some((
                tab.id,
                self.now_ms(),
                [chrome::WITHHELD, chrome::WITHHELD_SHORT],
            ));
            self.frame_dirty = true;
        }
        held
    }

    /// What the client's row says, for the tab shown, of a paste held back
    /// or a selection copied.
    pub(super) fn withheld_shown(&self) -> Option<[&'static str; 2]> {
        let shown = self.tabs.get(self.active).map(|t| t.id);
        self.withheld_ms
            .filter(|(id, at, _)| Some(*id) == shown && self.now_ms() - at <= WITHHELD_MS)
            .map(|w| w.2)
    }

    /// The page of tab `id` asked something of Brev, and its runtime gave
    /// the request the id `request` (SPEC-J.2.2 to SPEC-J.2.4).
    pub(super) fn msg_requested(&mut self, id: TabId, request: i32, kind: u8, bytes: Vec<u8>) {
        let bytes = Zeroizing::new(bytes);
        // `msg_copy` and `msg_drop` are no requests (SPEC-K.2.11,
        // SPEC-K.2.12): done here, for a sealed page that has `messaging`.
        if matches!(
            MsgKind::from_code(kind),
            Some(MsgKind::Copy | MsgKind::Drop)
        ) {
            let on = self.tab(id).is_some_and(|t| t.msg_state == ID_ON);
            let Some(s) = self.tab_mut(id).and_then(|t| t.sealed.as_mut()) else {
                return;
            };
            let h = i32::from_le_bytes(
                bytes
                    .get(..4)
                    .and_then(|b| b.try_into().ok())
                    .unwrap_or_default(),
            );
            if kind == MsgKind::Drop.code() {
                let _ = s.drop_handle(h);
                return;
            }
            if !on || s.store().text(h).is_none() {
                return;
            }
            // The window asks the user each time, on a press it gave the
            // page itself (SPEC-K.2.11, SPEC-K.2.13): a taken-over tab
            // process could ask at any time.
            let now = self.now_ms();
            let shown = self.index_of(id) == Some(self.active) && self.focused;
            let form_open = self.form_open();
            let may_ask = self.tab(id).is_some_and(|t| {
                t.msg_press_ms
                    .is_some_and(|at| now - at <= GESTURE_WINDOW_MS)
                    && shown
                    && t.running()
                    && !t.hidden
                    && t.question().is_none()
                    && !form_open
            });
            if may_ask {
                self.msg_ask(id, MsgAsk::Copy { letter: h });
            } else if let Some(tab) = self.tab_mut(id) {
                tab.log(format!(
                    "[host] msg_copy: refused by the main process (no unused press of the user's within {GESTURE_WINDOW_MS} ms, or the client may not ask now)"
                ));
            }
            return;
        }
        let now = self.now_ms();
        let shown = self.index_of(id) == Some(self.active) && self.focused;
        let has_user = self.wallet.is_some();
        let form_open = self.form_open();
        let Some(tab) = self.tab(id) else {
            return;
        };
        let state = self.msg_state_of(tab.grant_scope.as_deref(), &tab.grantable);
        // No plain text for a sealed page or origin (SPEC-K.2.1), and the
        // imports of bilaga K only for a sealed page.
        let sealed = tab.sealed.is_some();
        let plain = kind == MSG_OPEN || seal_parts(&bytes).is_some_and(|p| p.2 == msg::ART_TEXT);
        let sealed_origin = sealed
            || tab
                .origin
                .as_deref()
                .is_some_and(|o| self.grants.is_sealed(o));
        let refused =
            (plain && kind != MSG_DEVICE && sealed_origin) || (kind > MSG_OPEN && !sealed);
        let sane = !refused
            && (formed(kind, &bytes) || sealed_formed(kind, &bytes))
            && tab.origin.is_some()
            && tab.msg_pending.len() < msg::MAX_PENDING as usize
            && !tab.msg_pending.iter().any(|p| p.request == request);
        let may_ask =
            shown && tab.running() && !tab.hidden && tab.question().is_none() && !form_open;
        let press = tab
            .msg_press_ms
            .filter(|at| now - at <= GESTURE_WINDOW_MS && may_ask);
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        while tab.msg_times.front().is_some_and(|at| now - at >= 60_000) {
            tab.msg_times.pop_front();
        }
        let sane = sane && tab.msg_times.len() < msg::MAX_REQUESTS_PER_MINUTE as usize;
        if sane {
            tab.msg_times.push_back(now);
        }
        let allowed = match kind {
            MSG_DEVICE => state != ID_OFF,
            _ => state == ID_ON,
        };
        if !sane || !allowed {
            tab.log(format!(
                "[host] msg {request}: E_DENIED (decided by the main process)"
            ));
            tab.send(&ToTab::MsgDone {
                kind: 0,
                id: request,
                code: err::E_DENIED,
                bytes: Vec::new(),
            });
            tab.tick_due = true;
            return;
        }
        tab.msg_pending.push(MsgPending {
            request,
            kind,
            bytes,
            ticket: None,
            press,
            approved: false,
            forward: None,
        });
        if state == ID_ON && kind == MsgKind::Forward.code() {
            return self.forward_ask(id, request, press);
        }
        if state == ID_ON {
            self.msg_send(id, request);
            return;
        }
        if !has_user {
            // A client without a user: the answer is no, and it is kept
            // as anybody's no is (SPEC-J.2.10).
            self.messaging_answered(id, request, false);
            return;
        }
        if press.is_none() {
            if let Some(tab) = self.tab_mut(id) {
                tab.log(format!(
                    "[host] msg_device {request}: E_DENIED (the client may not ask now: no unused press of the user's given to the page within {GESTURE_WINDOW_MS} ms, its tab is not the one shown in a window with the focus, or another question or a login waits)"
                ));
            }
            self.msg_answer(id, request, Err(err::E_DENIED));
            return;
        }
        let ask = match self.who() {
            Some(who) => MsgAsk::Messaging {
                request,
                who: who.clone(),
            },
            None => MsgAsk::Login { request },
        };
        self.msg_ask(id, ask);
    }

    /// Put `ask` for tab `id`: the press it was put on is used, and the
    /// mouse is the user's for it (SPEC-E.2.4).
    fn msg_ask(&mut self, id: TabId, ask: MsgAsk) {
        let now = self.now_ms();
        if self.lock == Some(id) {
            self.release_lock(vy_abi::lock::BY_CLIENT);
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.msg_press_ms = None;
            tab.msg_ask = Some(ask);
            tab.ask_shown(now);
        }
        self.relayout();
        self.frame_dirty = true;
    }

    /// The user answered the question of Brev of tab `id`, the active
    /// tab's.
    pub(super) fn msg_ask_answered(&mut self, id: TabId, allow: bool) {
        let now = self.now_ms();
        let Some(ask) = self.tab(id).and_then(|t| t.msg_ask.clone()) else {
            return;
        };
        if matches!(ask, MsgAsk::Login { .. }) && allow {
            // "Logga in": the question stays, and becomes the question
            // about the site once somebody is logged in.
            self.open_login(Some(id));
            return;
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.msg_ask = None;
            tab.ask_shown(now);
        }
        if self.panel.as_ref().is_some_and(|p| p.for_tab == Some(id)) {
            self.panel = None;
        }
        match ask {
            MsgAsk::Login { request } | MsgAsk::Messaging { request, .. } => {
                self.messaging_answered(id, request, allow);
            }
            // The page is told nothing, yes or no (SPEC-K.2.11).
            MsgAsk::Copy { letter } => {
                let tab = self.tab(id).filter(|t| t.msg_state == ID_ON);
                let text = tab
                    .and_then(|t| t.sealed.as_ref()?.store().text(letter))
                    .filter(|_| allow)
                    .map(|t| Zeroizing::new(t.to_string()));
                if let Some(text) = text {
                    self.copied(&text);
                }
            }
            MsgAsk::Forward { request, .. } if allow => self.msg_send(id, request),
            MsgAsk::Forward { request, .. } => {
                if let Some(s) = self.tab_mut(id).and_then(|t| t.sealed.as_mut()) {
                    s.forward_refused();
                }
                self.msg_answer(id, request, Err(err::E_DENIED));
            }
            MsgAsk::Peer { request, .. } => {
                let pending = self
                    .tab_mut(id)
                    .and_then(|t| t.msg_pending.iter_mut().find(|p| p.request == request));
                match pending {
                    Some(p) if allow => {
                        p.approved = true;
                        self.msg_send(id, request);
                    }
                    _ => self.msg_answer(id, request, Err(err::E_DENIED)),
                }
            }
        }
    }

    /// `text`, of a letter, in the system's clipboard: one of the texts no
    /// page is given (SPEC-K.2.11, SPEC-K.4.3).
    fn copied(&mut self, text: &str) {
        self.config.clipboard.write(text);
        self.copied_letters.push_back(letter_hash(text));
        while self.copied_letters.len() > COPIED_LETTERS {
            self.copied_letters.pop_front();
        }
    }

    /// Ctrl+C after the user pressed in a letter of the active tab they
    /// may select in (SPEC-K.4.3): the key is not the page's, whatever the
    /// selection holds, so that the page learns nothing of the text by it
    /// (granskning 0142, fynd 4). What is selected goes to the clipboard,
    /// and the client's row says so for a while (fynd 2). False when the
    /// user has pressed elsewhere since.
    pub(super) fn copy_letter_selection(&mut self) -> bool {
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        let (id, s) = (tab.id, tab.sealed.as_ref());
        if !s.is_some_and(vy_sealed::Instance::selecting) {
            return false;
        }
        if let Some(text) = s.and_then(vy_sealed::Instance::selected) {
            self.copied(&text);
            self.withheld_ms = Some((id, self.now_ms(), [chrome::COPIED, chrome::COPIED_SHORT]));
            self.frame_dirty = true;
        }
        true
    }

    /// The user's primary button went down or up, or the pointer moved
    /// with it down (`kind`), at page point `at` in the active tab: the
    /// selection in a letter (SPEC-K.4.3). The page gets the event as ever
    /// and never learns what is selected.
    pub(super) fn letter_select(&mut self, kind: i32, at: (f32, f32)) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if tab.sealed.as_mut().is_some_and(|s| s.pointer(kind, at)) {
            sealed_redraw(tab);
            self.frame_dirty = true;
        }
        // The latest selection is the one Ctrl+C copies.
        if kind == vy_abi::event::POINTER_DOWN
            && tab
                .sealed
                .as_ref()
                .is_some_and(vy_sealed::Instance::selecting)
        {
            tab.selection.clear();
        }
    }

    /// `msg_forward` (SPEC-K.2.10): the client asks in its row every time,
    /// on the press the page asked with, naming whom the letter is from
    /// and the account the talk goes to; a yes seals the letter's text to
    /// it ([`Shell::msg_send`]).
    fn forward_ask(&mut self, id: TabId, request: i32, press: Option<i64>) {
        let me = self.who().map(|w| (w.name.clone(), w.service.clone()));
        let own = |(n, s): (&str, &str)| (n.to_string(), s.to_string());
        let mut may_ask = false;
        let names = self.tab(id).and_then(|t| {
            let p = t.msg_pending.iter().find(|p| p.request == request)?;
            let s = t.sealed.as_ref()?;
            may_ask = s.may_ask_forward();
            let (letter, talk) = handles(&p.bytes);
            let to = s.name_of(talk).filter(|_| s.store().is_talk(talk))?;
            s.store().is_letter(letter).then_some(())?;
            let via = s.via_of(letter).map(own);
            Some((s.name_of(letter).map(own).or(me)?, own(to), via))
        });
        let Some((from, to, via)) = names else {
            return self.msg_answer(id, request, Err(err::E_ARG));
        };
        if press.is_none() || !may_ask {
            if let Some(tab) = self.tab_mut(id) {
                tab.log(format!(
                    "[host] msg_forward {request}: E_DENIED (the client may not ask now, or the user has said no {} times)",
                    vy_sealed::FORWARD_NOES
                ));
            }
            return self.msg_answer(id, request, Err(err::E_DENIED));
        }
        self.msg_ask(
            id,
            MsgAsk::Forward {
                request,
                from,
                to,
                via,
            },
        );
    }

    /// The user answered whether tab `id`'s site may send and receive
    /// letters in their name (SPEC-J.2.1): a yes for the account logged
    /// in, a no for whoever is, also nobody. Kept for the origin; every
    /// open page of it is told, and `request` is answered.
    fn messaging_answered(&mut self, id: TabId, request: i32, allow: bool) {
        let account = self.who().map(|w| w.account);
        let Some(tab) = self.tab(id) else {
            return;
        };
        let scope = tab
            .grant_scope
            .clone()
            .filter(|_| tab.grantable.contains(&MESSAGING));
        let yes_for = account.filter(|_| allow);
        let Some(scope) = scope.filter(|_| allow == yes_for.is_some()) else {
            self.msg_answer(id, request, Err(err::E_DENIED));
            return;
        };
        self.grants.set_messaging(&scope, yes_for);
        // Told before the answer comes (SPEC-J.2.10, as SPEC-G.2.6).
        self.settle_messaging();
        if allow {
            self.msg_send(id, request);
        } else {
            self.msg_answer(id, request, Err(err::E_DENIED));
        }
    }

    /// The answer about Brev changed for some origin, or who is logged
    /// in did: every open page is told what it may ask now, and a
    /// question about the site that the answer settles is settled.
    fn settle_messaging(&mut self) {
        let now = self.now_ms();
        let ids: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
        for id in ids {
            self.refresh_messaging(id, true);
            let Some(tab) = self.tab_mut(id) else {
                continue;
            };
            let state = tab.msg_state;
            let settled = match &tab.msg_ask {
                Some(MsgAsk::Messaging { request, .. }) if state != ID_ASK => Some(*request),
                _ => None,
            };
            let Some(request) = settled else {
                continue;
            };
            tab.msg_ask = None;
            tab.ask_shown(now);
            if state == ID_ON {
                self.msg_send(id, request);
            } else {
                self.msg_answer(id, request, Err(err::E_DENIED));
            }
        }
        self.relayout();
        self.frame_dirty = true;
    }

    /// Somebody logged in: a page that waited for a login is asked about
    /// now, as any page is, unless the account has answered for its site
    /// before.
    pub(super) fn msg_logged_in(&mut self, who: &Who) {
        let now = self.now_ms();
        let ids: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
        for id in &ids {
            if let Some(tab) = self.tab_mut(*id) {
                if let Some(MsgAsk::Login { request }) = tab.msg_ask {
                    tab.msg_ask = Some(MsgAsk::Messaging {
                        request,
                        who: who.clone(),
                    });
                    tab.ask_shown(now);
                }
            }
        }
        self.settle_messaging();
    }

    /// Nobody is logged in any more: `messaging` is taken back from every
    /// page (SPEC-J.2.1), and what waited on the wallet is answered no. A
    /// question about the site becomes the question whether to log in; a
    /// question about a peer goes.
    pub(super) fn msg_logged_out(&mut self) {
        let now = self.now_ms();
        let ids: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
        for id in ids {
            let Some(tab) = self.tab_mut(id) else {
                continue;
            };
            let mut gone: Vec<i32> = tab
                .msg_pending
                .iter()
                .filter(|p| p.ticket.is_some())
                .map(|p| p.request)
                .collect();
            match tab.msg_ask.clone() {
                Some(MsgAsk::Messaging { request, .. }) => {
                    tab.msg_ask = Some(MsgAsk::Login { request });
                    tab.ask_shown(now);
                }
                Some(MsgAsk::Peer { request, .. } | MsgAsk::Forward { request, .. }) => {
                    tab.msg_ask = None;
                    tab.ask_shown(now);
                    gone.push(request);
                }
                Some(MsgAsk::Copy { .. }) => {
                    tab.msg_ask = None;
                    tab.ask_shown(now);
                }
                _ => {}
            }
            for request in gone {
                self.msg_answer(id, request, Err(err::E_DENIED));
            }
        }
        self.settle_messaging();
    }

    /// A click on the badge of `messaging`: taken back when it is given
    /// (SPEC-J.2.1), and what waits on the wallet is answered no; a no
    /// that was kept is forgotten, so that the page's next `msg_device`
    /// asks again.
    pub(super) fn toggle_messaging(&mut self, id: TabId) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let Some(scope) = tab
            .grant_scope
            .clone()
            .filter(|_| tab.grantable.contains(&MESSAGING))
        else {
            return;
        };
        let was_on = tab.msg_state == ID_ON;
        let waiting: Vec<i32> = tab.msg_pending.iter().map(|p| p.request).collect();
        self.grants.forget_messaging(&scope);
        if was_on {
            for request in waiting {
                self.msg_answer(id, request, Err(err::E_DENIED));
            }
        }
        self.settle_messaging();
    }

    /// Hand the wallet the request `request` of tab `id`, for the origin
    /// the shell fetched the page from.
    fn msg_send(&mut self, id: TabId, request: i32) {
        self.id_ticket += 1;
        let ticket = self.id_ticket;
        let job = self.tab_mut(id).and_then(|tab| {
            let origin = tab.origin.clone()?;
            let p = tab.msg_pending.iter_mut().find(|p| p.request == request)?;
            p.ticket = Some(ticket);
            let ask = match p.kind {
                MSG_DEVICE => BrevAsk::Device {
                    op: p.bytes[0],
                    challenge: p.bytes[1..].to_vec(),
                },
                MSG_SEAL => {
                    let (to, recipient, art, text) = seal_parts(&p.bytes)?;
                    BrevAsk::Seal {
                        to,
                        recipient: recipient.to_vec(),
                        art,
                        text: Zeroizing::new(text.to_vec()),
                        approved: p.approved,
                    }
                }
                MSG_OPEN => BrevAsk::Open {
                    envelope: p.bytes.to_vec(),
                },
                // Bilaga K: a held letter is opened by the wallet first,
                // a talk tried; a size is the client's alone.
                _ => match MsgKind::from_code(p.kind)? {
                    MsgKind::Hold => BrevAsk::Open {
                        envelope: p.bytes.to_vec(),
                    },
                    MsgKind::Talk => {
                        let (to, recipient) = talk_parts(&p.bytes)?;
                        BrevAsk::Talk {
                            to,
                            recipient: recipient.to_vec(),
                            approved: p.approved,
                        }
                    }
                    // After the user's yes: the letter's text, as art 0,
                    // to the talk's recipient (SPEC-K.2.10).
                    MsgKind::Forward => {
                        let (letter, talk) = handles(&p.bytes);
                        let Ok(Typed::Send {
                            text,
                            recipient,
                            approved,
                            from,
                            ..
                        }) = tab.sealed.as_mut()?.forward(letter, talk)
                        else {
                            return None;
                        };
                        let (art, sealed) = vy_sealed::payload(&text, from.as_ref());
                        p.forward = Some((text, from));
                        let (to, peer) = talk_parts(&recipient)?;
                        BrevAsk::Seal {
                            to,
                            recipient: peer.to_vec(),
                            art,
                            text: sealed,
                            approved,
                        }
                    }
                    _ => return None,
                },
            };
            Some((origin, ask))
        });
        if self
            .tab(id)
            .and_then(|t| t.msg_pending.iter().find(|p| p.request == request))
            .is_some_and(|p| p.kind == MsgKind::Measure.code())
        {
            let answer = self
                .tab_mut(id)
                .and_then(|t| {
                    let p = t.msg_pending.iter().find(|p| p.request == request)?;
                    let bytes = p.bytes.to_vec();
                    let scale = t.sent_size.2;
                    let s = t.sealed.as_mut()?;
                    s.set_scale(scale);
                    Some(s.measure(&bytes).map(|a| a.to_vec()).map_err(|r| r.code()))
                })
                .unwrap_or(Err(err::E_DENIED));
            self.msg_answer(id, request, answer);
            return;
        }
        let sent = match (job, &self.wallet) {
            (Some((origin, ask)), Some(wallet)) => wallet.brev(ticket, &origin, ask),
            _ => false,
        };
        if !sent {
            self.msg_answer(id, request, Err(err::E_DENIED));
        }
    }

    /// The wallet answered the job `ticket`.
    pub(super) fn msg_heard(&mut self, ticket: u64, answer: Result<Vec<u8>, Refused>) {
        if self.sealed_heard(ticket, &answer) {
            return;
        }
        let now = self.now_ms();
        let shown_tab = self
            .tabs
            .get(self.active)
            .map(|t| t.id)
            .filter(|_| self.focused);
        let form_open = self.form_open();
        let found = self.tabs.iter().find_map(|t| {
            let p = t.msg_pending.iter().find(|p| p.ticket == Some(ticket))?;
            Some((t.id, p.request))
        });
        // A page that left before its answer came gets none (SPEC-J.2.5).
        let Some((id, request)) = found else {
            return;
        };
        let peer = match answer {
            Ok(bytes) => {
                let bytes = self.sealed_answer(id, request, bytes);
                self.msg_answer(id, request, bytes);
                return;
            }
            Err(Refused::Yes(peer)) => peer,
            Err(why) => {
                self.msg_answer(id, request, Err(code_of(&why)));
                return;
            }
        };
        // The user is asked about the peer only on the press the page
        // asked with, unused since, in the tab that is shown, while
        // nothing else waits for the user (SPEC-J.2.3, SPEC-J.2.7).
        let may_ask = self.tab(id).is_some_and(|tab| {
            let p = tab.msg_pending.iter().find(|p| p.request == request);
            let press = p.and_then(|p| p.press.filter(|_| !p.approved));
            press.is_some()
                && tab.msg_press_ms == press
                && press.is_some_and(|at| now - at <= 10 * GESTURE_WINDOW_MS)
                && shown_tab == Some(id)
                && tab.running()
                && !tab.hidden
                && tab.question().is_none()
                && !form_open
        });
        if !may_ask {
            if let Some(tab) = self.tab_mut(id) {
                tab.log(format!(
                    "[host] msg_seal {request}: E_DENIED (the user has not said yes to the account, and the client may not ask now)"
                ));
            }
            self.msg_answer(id, request, Err(err::E_DENIED));
            return;
        }
        if let Some(p) = self
            .tab_mut(id)
            .and_then(|t| t.msg_pending.iter_mut().find(|p| p.request == request))
        {
            p.ticket = None;
        }
        self.msg_ask(id, MsgAsk::Peer { request, peer });
    }

    /// What the wallet gave for a request of bilaga K, as the page gets
    /// it: a handle for a held letter's text, a talk's handle; anything
    /// else as it is (SPEC-K.2.3, SPEC-K.2.7).
    fn sealed_answer(&mut self, id: TabId, request: i32, bytes: Vec<u8>) -> Result<Vec<u8>, i32> {
        let Some(tab) = self.tab_mut(id) else {
            return Err(err::E_DENIED);
        };
        let Some(p) = tab.msg_pending.iter_mut().find(|p| p.request == request) else {
            return Err(err::E_DENIED);
        };
        let (kind, asked, approved) = (MsgKind::from_code(p.kind), p.bytes.to_vec(), p.approved);
        let (forward, sealed_kind) = (p.forward.take(), p.kind > MSG_OPEN);
        // A request of bilaga K gets an answer only through the tab's
        // instance, so that nothing of the wallet's (an account's name) is
        // passed on as it is (granskning 0142, fynd 9).
        let Some(s) = tab.sealed.as_mut().filter(|_| sealed_kind) else {
            return match kind {
                _ if sealed_kind => Err(err::E_DENIED),
                Some(MsgKind::Open) => Ok(vy_id::brev::as_text(Zeroizing::new(bytes)).to_vec()),
                _ => Ok(bytes),
            };
        };
        let made = match (kind, forward) {
            (Some(MsgKind::Hold), _) => s.hold(&Zeroizing::new(bytes)),
            // The wallet's answer is the device, the account's ID service
            // with its length in a byte, and its name.
            (Some(MsgKind::Talk), _) => match talked(&bytes) {
                Some((device, account)) => s.talk(asked, device, approved).inspect(|out| {
                    let h = i32::from_le_bytes(out[..4].try_into().unwrap_or_default());
                    s.name_talk(h, account);
                }),
                None => Err(vy_sealed::Refusal::Arg),
            },
            (Some(MsgKind::Forward), Some((text, from))) => {
                s.sent(handles(&asked).1, text, from, &bytes)
            }
            _ => Err(vy_sealed::Refusal::Arg),
        };
        made.map_err(|r| r.code())
    }

    /// A key or a pointer event for the active tab, true when it is not
    /// the page's: the client's box takes a key while it has the keys, all
    /// but Tab and Escape, and the pointer within it; Tab, and a press
    /// outside the box, move the focus from it (SPEC-K.4.1). After a page
    /// left while a box had the keys, the next one gets none but Tab until
    /// the user's press or Tab. The window goes by what it saw itself
    /// (SPEC-K.2.13); a press it takes is no press for the page
    /// (granskning 0134, fynd 6).
    pub(super) fn sealed_key(&mut self, kind: i32, a: i32, b: i32) -> bool {
        use vy_abi::{event, key};
        let tab_key = kind == event::KEY_DOWN && a == key::TAB;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let focus = tab.focus.map(|f| f as u32);
            let at = (a as f32 / 100.0, b as f32 / 100.0);
            match (kind, tab.sealed.as_mut()) {
                (event::KEY_DOWN, Some(s)) if tab_key => s.release(focus, None),
                (event::POINTER_DOWN, Some(s)) => s.release(focus, Some(at)),
                _ => {}
            }
            // The user's press, also in a box, or Tab gives the keys back.
            tab.keys_kept &= !(tab_key || kind == event::POINTER_DOWN);
            let pointer = matches!(
                kind,
                event::POINTER_DOWN | event::POINTER_UP | event::POINTER_MOVE
            );
            if pointer && tab.sealed.as_ref().is_some_and(|s| s.holds(focus, at)) {
                return true;
            }
            if tab.keys_kept && (kind == event::KEY_DOWN || kind == event::KEY_UP) && a != key::TAB
            {
                return true;
            }
        }
        if (kind != event::KEY_DOWN && kind != event::KEY_UP) || a == key::TAB || a == key::ESCAPE {
            return false;
        }
        if kind == event::KEY_DOWN {
            return self.sealed_input(Input::Key(a, b));
        }
        self.tabs.get(self.active).is_some_and(typing)
    }

    /// What the user typed or pressed for the active tab, while a box of
    /// the client's has the keys (SPEC-K.4.1): whether the box took it.
    /// Enter seals the draft to the talk, and the page gets `MSG_SENT`
    /// when the wallet has answered; Enter in the search box gives the
    /// page `MSG_SHOW` (SPEC-K.2.8, SPEC-K.2.9).
    pub(super) fn sealed_input(&mut self, input: Input<'_>) -> bool {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return false;
        };
        let focus = tab.focus.map(|f| f as u32);
        let Some(s) = tab.sealed.as_mut() else {
            return false;
        };
        let Some(typed) = s.input(focus, input) else {
            return false;
        };
        match typed {
            Typed::Send {
                talk,
                text,
                recipient,
                approved,
                ..
            } => {
                self.id_ticket += 1;
                let ticket = self.id_ticket;
                let ask = talk_parts(&recipient).map(|(to, peer)| BrevAsk::Seal {
                    to,
                    recipient: peer.to_vec(),
                    art: msg::ART_TEXT,
                    text: Zeroizing::new(text.as_bytes().to_vec()),
                    approved,
                });
                s.park(ticket, talk, text);
                let sent = match (ask, tab.origin.as_deref(), &self.wallet) {
                    (Some(ask), Some(origin), Some(w)) => w.brev(ticket, origin, ask),
                    _ => false,
                };
                if !sent {
                    self.sealed_heard(ticket, &Err(Refused::Denied));
                }
            }
            Typed::Show { letter, y_x100 } => {
                tab.send(&ToTab::MsgDone {
                    kind: crate::ipc::SEALED_SHOW,
                    id: letter,
                    code: y_x100,
                    bytes: Vec::new(),
                });
                tab.tick_due = true;
            }
            Typed::Redraw | Typed::Nothing => {}
        }
        if let Some(tab) = self.tabs.get_mut(self.active) {
            sealed_redraw(tab);
        }
        self.frame_dirty = true;
        true
    }

    /// The wallet answered what a compose box handed it, if `ticket` was
    /// that: the page gets `MSG_SENT`, or the text is in the box again.
    fn sealed_heard(&mut self, ticket: u64, answer: &Result<Vec<u8>, Refused>) -> bool {
        for tab in &mut self.tabs {
            let Some(s) = tab.sealed.as_mut() else {
                continue;
            };
            let Some((talk, text)) = s.unpark(ticket) else {
                continue;
            };
            let sent = match answer {
                Ok(sealed) => s.sent(talk, text, None, sealed).map_err(|r| r.code()),
                Err(why) => {
                    s.unsent(talk, text);
                    Err(code_of(why))
                }
            };
            let (code, bytes) = sent.map_or_else(|c| (c, Vec::new()), |b| (err::OK, b));
            tab.send(&ToTab::MsgDone {
                kind: crate::ipc::SEALED_SENT,
                id: talk,
                code,
                bytes,
            });
            tab.tick_due = true;
            sealed_redraw(tab);
            self.frame_dirty = true;
            return true;
        }
        false
    }

    /// Answer the request `request` of tab `id`, once (SPEC-J.2.5).
    fn msg_answer(&mut self, id: TabId, request: i32, answer: Result<Vec<u8>, i32>) {
        let now = self.now_ms();
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let Some(at) = tab.msg_pending.iter().position(|p| p.request == request) else {
            return;
        };
        let p = tab.msg_pending.remove(at);
        // A forward that was not sealed gives back what it held.
        if let (Some((text, _)), Some(s)) = (p.forward, tab.sealed.as_mut()) {
            s.let_go(text.len());
        }
        if tab
            .msg_ask
            .as_ref()
            .is_some_and(|a| a.request() == Some(request))
        {
            tab.msg_ask = None;
            tab.ask_shown(now);
        }
        let (code, bytes) = match answer {
            Ok(bytes) => (err::OK, bytes),
            Err(code) => (code, Vec::new()),
        };
        if tab.running() {
            tab.send(&ToTab::MsgDone {
                kind: 0,
                id: request,
                code,
                bytes,
            });
            tab.tick_due = true;
        }
    }
}

/// Whether a box of the client's has the keys in tab `tab` (SPEC-K.4.1).
pub(super) fn typing(tab: &super::Tab) -> bool {
    let focus = tab.focus.map(|f| f as u32);
    tab.sealed.as_ref().is_some_and(|s| s.typing(focus))
}

/// The most letters' texts the window remembers having copied
/// ([`Shell::letter_withheld`]).
const COPIED_LETTERS: usize = 4096;

/// How long the client's row says that a paste was held back.
pub(super) const WITHHELD_MS: i64 = 4_000;

/// Whether `text` is at most one character as the user sees it, as a key
/// or an emoji picker gives it, ten scalar values at most: a character
/// with marks after it, one variation selector right after it, a skin
/// tone right after a picture, tags only after a black flag, pictures
/// joined by ZWJ, or a flag of two regional indicators.
pub(super) fn one_character(text: &str) -> bool {
    let picture = |c: char| matches!(c, '\u{2600}'..='\u{27BF}' | '\u{2B1B}'..='\u{2B55}' | '\u{1F000}'..='\u{1FAFF}');
    let flag = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c);
    let chars: Vec<char> = text.chars().take(11).collect();
    let Some(&first) = chars.first() else {
        return true;
    };
    if flag(first) {
        return chars.len() == 1 || (chars.len() == 2 && flag(chars[1]));
    }
    let (mut base, mut last) = (first, first);
    for &c in &chars[1..] {
        let ok = match c {
            '\u{300}'..='\u{36F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}' => true,
            '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}' => last == base,
            '\u{1F3FB}'..='\u{1F3FF}' => last == base && picture(base),
            '\u{E0020}'..='\u{E007F}' => base == '\u{1F3F4}',
            '\u{200D}' => last != c && picture(base),
            _ => last == '\u{200D}' && picture(c),
        };
        if !ok {
            return false;
        }
        if last == '\u{200D}' {
            base = c;
        }
        last = c;
    }
    chars.len() <= 10
}

/// SHA-256 of a letter's text as the clipboard holds it, its line ends
/// made one (a clipboard may give `\r\n` back for `\n`).
fn letter_hash(text: &str) -> [u8; 32] {
    vy_runtime::sha256(text.replace('\r', "").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-J.2.7: the process with the window tries the form of what the
    /// tab process passes on again, as the runtime tried it: an action
    /// and a challenge of 1 to 1 024 bytes; a recipient and a text with
    /// its length and nothing more; an envelope of at most 34 322 bytes.
    #[test]
    fn spec_j_2_7_the_main_process_tries_the_form_again() {
        assert!(formed(MSG_DEVICE, b"\x01q"));
        assert!(formed(MSG_DEVICE, b"\x02q"));
        assert!(!formed(MSG_DEVICE, b"\x03q"));
        assert!(!formed(MSG_DEVICE, b"\x01"));
        assert!(!formed(MSG_DEVICE, &[1; 1026]));
        let mut seal = vec![msg::TO_SESSION];
        seal.extend_from_slice(&[7; 16]);
        seal.push(msg::ART_DATA);
        seal.extend_from_slice(&3u32.to_le_bytes());
        seal.extend_from_slice(b"hej");
        assert!(formed(MSG_SEAL, &seal));
        assert_eq!(
            seal_parts(&seal),
            Some((msg::TO_SESSION, &[7u8; 16][..], msg::ART_DATA, &b"hej"[..]))
        );
        let mut strange = seal.clone();
        strange[17] = 2;
        assert!(!formed(MSG_SEAL, &strange), "an art that is neither");
        seal.push(0);
        assert!(!formed(MSG_SEAL, &seal), "a byte too many");
        let mut bundle = vec![msg::TO_BUNDLE, 2, 0, 9, 9, msg::ART_TEXT];
        bundle.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            seal_parts(&bundle),
            Some((msg::TO_BUNDLE, &[9u8, 9][..], msg::ART_TEXT, &b""[..]))
        );
        assert!(
            !formed(MSG_SEAL, &[msg::TO_BUNDLE, 0, 0, 0, 0, 0, 0, 0]),
            "no bundle"
        );
        assert!(formed(MSG_OPEN, &[1]));
        assert!(!formed(MSG_OPEN, &[]));
        assert!(!formed(MSG_OPEN, &vec![1; msg::MAX_ENVELOPE as usize + 1]));
        assert!(!formed(9, &[1, 1]));
        assert_eq!(code_of(&Refused::Expired), err::E_NET);
        assert_eq!(code_of(&Refused::Arg), err::E_ARG);
        assert_eq!(code_of(&Refused::Denied), err::E_DENIED);
    }

    /// Granskning 0142, fynd 9: the wallet's answer to a request of
    /// bilaga K reaches a page only through the tab's instance. Without
    /// one it is `E_DENIED`, never the wallet's bytes, which for `msg_talk`
    /// hold the account's name; a request of bilaga J gets them as ever.
    #[test]
    fn a_sealed_answer_without_an_instance_is_denied() {
        let mut shell = crate::headless::headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let id = shell.open_tab(None);
        let wallet = [&[5u8; 16][..], &[2], b"id", b"bosse"].concat();
        for (request, kind, answer) in [
            (7, MsgKind::Talk.code(), Err(err::E_DENIED)),
            (8, MSG_DEVICE, Ok(wallet.clone())),
        ] {
            shell.tab_mut(id).unwrap().msg_pending.push(MsgPending {
                request,
                kind,
                bytes: Zeroizing::new(vec![1; 17]),
                ticket: None,
                press: None,
                approved: false,
                forward: None,
            });
            assert_eq!(shell.sealed_answer(id, request, wallet.clone()), answer);
        }
    }

    /// Granskning 0135, fynd 3, and 0140, fynd 3: what an input method
    /// leaves that the user sees as one character is what a key gives, and
    /// is not held back as a copied letter: a thumb with a skin tone, a
    /// flag, a keycap, a family, a couple with a heart, the flag of
    /// Scotland, the pirate flag. Two characters are tried, and so are
    /// tags after a letter, runs of variation selectors, ZWJ between what
    /// is no picture, and anything longer than ten scalar values.
    #[test]
    fn one_character_is_what_the_user_sees_as_one() {
        let scotland = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}";
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let couple =
            "\u{1F469}\u{1F3FD}\u{200D}\u{2764}\u{FE0F}\u{200D}\u{1F48B}\u{200D}\u{1F468}\u{1F3FB}";
        let (thumb, flag) = ("\u{1F44D}\u{1F3FD}", "\u{1F1F8}\u{1F1EA}");
        let (keycap, pirate) = ("1\u{FE0F}\u{20E3}", "\u{1F3F4}\u{200D}\u{2620}\u{FE0F}");
        for one in [
            "", "a", "好", "e\u{301}", thumb, flag, keycap, family, couple, scotland, pirate,
        ] {
            assert!(one_character(one), "{one:?}");
        }
        let marks = format!("a{}", "\u{301}".repeat(10));
        let flags = format!("{flag}\u{1F1F3}\u{1F1F4}");
        for more in [
            "ab",
            "好的",
            "はい",
            &flags,
            "a\u{200D}b",
            "\u{1F44D}a",
            &marks,
            "a\u{E0068}\u{E0065}\u{E006A}",
            "a\u{FE0F}\u{FE0F}",
            "a\u{1F3FD}",
            "\u{2190}\u{200D}\u{2192}",
            "\u{2801}\u{200D}\u{2802}",
            "\u{1F44D}\u{200D}\u{200D}\u{1F44D}",
            "\u{1F3F4}\u{200D}\u{2620}\u{E0067}",
        ] {
            assert!(!one_character(more), "{more:?}");
        }
    }

    /// SPEC-K.4.1 (granskning 0140, fynd 1 and 2): the pointer within the
    /// box that has the keys is the client's, a move, a press and a release
    /// alike, and outside it the page's. After a page left with the keys
    /// the next one gets them back on a press, also one in a box of its own
    /// that already has them (the tab process said its node has focus); a
    /// move or a scroll gives them back to nobody.
    #[test]
    fn spec_k_4_1_the_pointer_in_the_box_is_the_clients() {
        use vy_abi::event::{POINTER_DOWN, POINTER_MOVE, POINTER_UP, SCROLL};
        let mut shell = crate::headless::headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let id = shell.open_tab(None);
        let compose = vy_dl::Compose {
            x: 0.0,
            y: 100.0,
            w: 300.0,
            h: 40.0,
            talk: 1,
            node: 2,
            look: 1,
            color: 0xff,
            max: 280,
        };
        let mut s = vy_sealed::Instance::new();
        s.pixels(&[vy_dl::Op::Compose(compose)], Some(2));
        let tab = shell.tab_mut(id).unwrap();
        (tab.sealed, tab.focus, tab.keys_kept) = (Some(s), Some(2), true);
        let kept = |shell: &Shell| shell.tab(id).is_some_and(|t| t.keys_kept);
        for kind in [POINTER_MOVE, SCROLL] {
            assert!(!shell.sealed_key(kind, 50_000, 50_000), "{kind}");
            assert!(kept(&shell), "{kind} gave the keys back");
        }
        for kind in [POINTER_MOVE, POINTER_DOWN, POINTER_UP] {
            assert!(
                shell.sealed_key(kind, 1_000, 11_000),
                "{kind} is the page's"
            );
        }
        assert!(!kept(&shell), "a press in the box kept the keys");
        assert!(shell.tab(id).is_some_and(typing), "the box let go");
        assert!(!shell.sealed_key(POINTER_MOVE, 1_000, 15_000), "outside");
    }
}
