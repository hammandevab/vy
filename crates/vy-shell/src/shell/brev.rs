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
}

impl MsgAsk {
    fn request(&self) -> i32 {
        match self {
            MsgAsk::Login { request }
            | MsgAsk::Messaging { request, .. }
            | MsgAsk::Peer { request, .. } => *request,
        }
    }

    /// The question as the chrome shows it, for the site `host`, whose
    /// publisher DNS may not confirm (SPEC-J.2.1, SPEC-7.4.7).
    pub(super) fn question<'a>(&'a self, host: &'a str, unconfirmed: bool) -> chrome::Ask<'a> {
        match self {
            MsgAsk::Login { .. } => chrome::Ask::MsgLogin { host, unconfirmed },
            MsgAsk::Messaging { who, .. } => chrome::Ask::Messaging {
                host,
                name: &who.name,
                service: &who.service,
                unconfirmed,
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

    /// The page of tab `id` asked something of Brev, and its runtime gave
    /// the request the id `request` (SPEC-J.2.2 to SPEC-J.2.4).
    pub(super) fn msg_requested(&mut self, id: TabId, request: i32, kind: u8, bytes: Vec<u8>) {
        let bytes = Zeroizing::new(bytes);
        let now = self.now_ms();
        let shown = self.index_of(id) == Some(self.active) && self.focused;
        let has_user = self.wallet.is_some();
        let form_open = self.form_open();
        let Some(tab) = self.tab(id) else {
            return;
        };
        let state = self.msg_state_of(tab.grant_scope.as_deref(), &tab.grantable);
        let sane = formed(kind, &bytes)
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
        });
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
                Some(MsgAsk::Peer { request, .. }) => {
                    tab.msg_ask = None;
                    tab.ask_shown(now);
                    gone.push(request);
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
                _ => BrevAsk::Open {
                    envelope: p.bytes.to_vec(),
                },
            };
            Some((origin, ask))
        });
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
                self.msg_answer(id, request, Ok(bytes));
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

    /// Answer the request `request` of tab `id`, once (SPEC-J.2.5).
    fn msg_answer(&mut self, id: TabId, request: i32, answer: Result<Vec<u8>, i32>) {
        let now = self.now_ms();
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let Some(at) = tab.msg_pending.iter().position(|p| p.request == request) else {
            return;
        };
        tab.msg_pending.remove(at);
        if tab.msg_ask.as_ref().is_some_and(|a| a.request() == request) {
            tab.msg_ask = None;
            tab.ask_shown(now);
        }
        let (code, bytes) = match answer {
            Ok(bytes) => (err::OK, bytes),
            Err(code) => (code, Vec::new()),
        };
        if tab.running() {
            tab.send(&ToTab::MsgDone {
                id: request,
                code,
                bytes,
            });
            tab.tick_due = true;
        }
    }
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
}
