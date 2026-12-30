//! The chrome (SPEC-9.6.1): tab strip, address bar, markers, capability
//! badges, the capability question, the loading bar, and the views the
//! shell draws in the page area itself (new tab, loading, error,
//! fallback, stopped). All of it is a display list rasterized by
//! `vy-render` with the bundled faces, like a page; no toolkit. A page can
//! never draw here: its own display list is rasterized into its own area
//! and composited under the chrome's (see `compose`). What the shell
//! asks the user it asks here too, where no page draws (SPEC-G.2.5): a
//! question over the address row ([`draw_dialog`]), and the account
//! panel, where a password is typed, over the tab strip and the row
//! ([`draw_panel`]). The page keeps its place, so a page cannot move
//! what is under the user's pointer by making the shell ask.
//!
//! Everything is laid out in logical pixels and depends only on the
//! [`View`], so a screenshot of the same state is the same pixels
//! (SPEC-2.1.5).

use crate::address::AddressField;
use crate::devtools::{self, Line, Pane};
use crate::markdown::Block;
use crate::process::TabId;
use vy_abi::{font, weight};
use vy_dl::DisplayList;
use vy_render::TextEngine;

/// Height of the tab strip in logical pixels.
pub const TAB_STRIP_H: f32 = 34.0;
/// Height of the address row.
pub const ADDRESS_H: f32 = 44.0;
/// Height of a question, laid over the address row.
pub const DIALOG_H: f32 = 40.0;
/// Height of the loading bar under the address row.
pub const LOADING_H: f32 = 3.0;
/// Width of a tab.
pub const TAB_W: f32 = 184.0;
/// The room, in logical pixels, the address text keeps before the
/// restricted marker gives up its reason (SPEC-7.4.3).
pub const MIN_ADDRESS_ROOM: f32 = 200.0;
/// The least width of the shell's window (SPEC-11.3.8): what the two
/// lines of a question about identity need beside their answers.
pub const MIN_WINDOW_W: f32 = 480.0;

// Paper and hairlines: white, one light grey (the tab strip, the field),
// ink, and one accent, a deep spruce, that only says "on": the field with
// the keys, a granted capability, the answer that does it. Red warns, and
// the client's question is pale yellow, in the row where no page draws.
const PAPER: u32 = 0xFFFF_FFFF;
const STONE: u32 = 0xF0F0_EDFF;
const RULE: u32 = 0xD4D4_CFFF;
const INK: u32 = 0x1A1A_18FF;
const MUTED: u32 = 0x6262_5CFF;
// The edge of a control (3:1, WCAG 1.4.11), and an arrow that cannot be
// pressed.
const DIM: u32 = 0x8A8A_84FF;
const ACCENT: u32 = 0x1F5F_45FF;
const SELECTION: u32 = 0xCFE3_D8FF;
// Red that reads at WCAG AA on paper and stone (granskning 0118, fynd 4).
const RESTRICTED: u32 = 0xB63E_22FF;
const DIALOG_BG: u32 = 0xFFF4_D6FF;
const DIALOG_EDGE: u32 = 0xD9BE_6AFF;
/// The host's text selection over the page area (SPEC-10.2.2): the
/// chrome's accent, translucent.
pub const SELECTION_OVERLAY: u32 = 0x1F5F_4548;
/// Find matches over the page area.
pub const FIND_MATCH: u32 = 0xF2C9_4C80;
/// The current find match.
pub const FIND_CURRENT: u32 = 0xEE7F_1AB0;
/// The op selected in devtools, outlined over the page.
pub const OUTLINE: u32 = 0xD633_6CFF;
/// Its fill.
pub const OUTLINE_FILL: u32 = 0xD633_6C30;
/// Width of the find bar.
pub const FIND_W: f32 = 380.0;
/// Height of the find bar.
pub const FIND_H: f32 = 36.0;

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// A rectangle.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    /// True when `(px, py)` is inside.
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
    /// Right edge.
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    /// Bottom edge.
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// One tab as the strip shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabInfo {
    /// The tab.
    pub id: TabId,
    /// Its title (the manifest's name, the address, or the file name).
    pub title: String,
    /// True while its page loads.
    pub loading: bool,
}

/// What the page area shows when the page itself is not drawing there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PageView<'a> {
    /// The page's own frame (composited over this area afterwards).
    Page,
    /// A new, empty tab: the welcome, with the shortcut that has the
    /// keyboard's focus ([`SHORTCUTS`]).
    Empty(Option<usize>),
    /// The page is being fetched.
    Loading {
        /// It is here, and is being checked, compiled and started.
        here: bool,
    },
    /// The page could not be loaded (SPEC-7.2.2).
    Error {
        /// Short title.
        title: &'a str,
        /// What happened.
        detail: &'a str,
        /// An address to offer to open externally.
        external: Option<&'a str>,
    },
    /// The manifest's `fallback` (SPEC-8.3.1).
    Fallback(&'a [Block]),
    /// The page stopped (a trap, `exit`, the budget) or its process is gone.
    Stopped {
        /// What the tab process, or the shell, said happened.
        reason: &'a str,
        /// What that means in plain words, when the shell can say: a
        /// stop by one of the client's own time limits (SPEC-5.3.3).
        explanation: Option<&'a str>,
        /// The page has an origin, and so may have something saved:
        /// "Rensa sidans lagring" is offered beside "Ladda om".
        can_clear: bool,
    },
}

/// What the user is being asked, in the shell's own row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask<'a> {
    /// May the page of this host (empty for a page that is a file) use
    /// this capability (SPEC-8.2.3)?
    Capability(&'a str, &'static str),
    /// May pages of this host, whose publisher DNS does not confirm, send
    /// to and receive from their own server (SPEC-7.4.7)? The host.
    Unconfirmed(&'a str),
    /// Remove everything the page's origin (this one) has saved with the
    /// client (SPEC-5.2.9)? Asked because the user chose "Rensa sidans
    /// lagring", and because it cannot be undone.
    ClearStorage(&'a str),
    /// May the page know who the user is (SPEC-G.2.1)? Asked when the
    /// page first asks for an assertion. The question says what the site
    /// is told: the account's name, its number and that an ID service
    /// vouches for it. It stands in the shell's own row, over the
    /// address, so every wording of it names the site.
    Identity {
        /// The site that asks: the page's host.
        host: &'a str,
        /// The account's name.
        name: &'a str,
        /// The ID service's host.
        service: &'a str,
        /// The page's publisher is not confirmed (SPEC-G.2.7): every
        /// wording says so.
        unconfirmed: bool,
    },
    /// The page asks who the user is and nobody is logged in to the
    /// client (SPEC-G.2.1): log in, and be asked about the page then, or
    /// say no. The no is kept as the no of somebody logged in is, so
    /// that it tells the page nothing of whether the user has an
    /// identity.
    Login {
        /// The site that asks: the page's host.
        host: &'a str,
        /// The page's publisher is not confirmed (SPEC-G.2.7).
        unconfirmed: bool,
    },
    /// May the site know who the user is and send and receive letters in
    /// their name, sealed and opened by the client with keys that stay
    /// in it (SPEC-J.2.1, SPEC-11.3.11)? Asked at the page's first
    /// `msg_device`. With nobody logged in the question is
    /// [`Ask::MsgLogin`].
    Messaging {
        /// The site that asks: the page's host.
        host: &'a str,
        /// The account's name.
        name: &'a str,
        /// The ID service's host.
        service: &'a str,
        /// The page's publisher is not confirmed (SPEC-J.2.1, SPEC-7.4.7):
        /// every wording says so.
        unconfirmed: bool,
        /// The page is sealed (bilaga K) and never sees a letter's text;
        /// else it reads the letters (bilaga J). Every wording says which
        /// (SPEC-11.3.13).
        sealed: bool,
    },
    /// The page asks for Brev and nobody is logged in: log in, and be
    /// asked then, or say no (SPEC-11.3.11).
    MsgLogin {
        /// The site that asks: the page's host.
        host: &'a str,
        /// The page's publisher is not confirmed (SPEC-J.2.1).
        unconfirmed: bool,
    },
    /// May the page write to this account, which the user has not
    /// written to from the site, or whose key is not the one it had
    /// (SPEC-J.2.3, SPEC-11.3.11)?
    Peer {
        /// The site that asks: the page's host.
        host: &'a str,
        /// The account's name.
        name: &'a str,
        /// The ID service that vouches for it.
        service: &'a str,
        /// The wallet knew the account with another key.
        changed: bool,
    },
    /// May the client put a letter's text in the system's clipboard, as a
    /// sealed page asked with `msg_copy` (SPEC-K.2.11, SPEC-11.3.13)?
    Copy {
        /// The site that asks: the page's host.
        host: &'a str,
    },
    /// May the client send this letter on, as a sealed page asked with
    /// `msg_forward` (SPEC-K.2.10, SPEC-11.3.13)? Each account is its name
    /// and its ID service, as in [`Ask::Peer`].
    Forward {
        /// The site that asks: the page's host.
        host: &'a str,
        /// The account the letter was first from, or the user's own: for
        /// a forward the user got, what its sender says (SPEC-K.2.16).
        from: (&'a str, &'a str),
        /// For a forward the user got, the account that sent it.
        via: Option<(&'a str, &'a str)>,
        /// The account it would go to.
        to: (&'a str, &'a str),
    },
}

impl Ask<'_> {
    /// The question as one sentence, for whoever reads it as text.
    pub fn question(&self) -> String {
        let (who, what) = self.row_lines();
        format!("{} {}", who[0], what[0])
    }

    /// The question as the shell's row shows it (SPEC-G.2.5,
    /// SPEC-11.3.8): what is asked and of which site, and under it what
    /// an answer means, each in wordings from the longest to the
    /// shortest. Every wording of the first line names the site, by the
    /// end of its name when it is long ([`host_tail`]), for the address
    /// is not in sight while the question is (review 0069:5); when the
    /// publisher is not confirmed, every wording of the first line says
    /// so (SPEC-7.4.7, SPEC-G.2.7).
    pub fn row_lines(&self) -> (Vec<String>, Vec<String>) {
        let own = |lines: &[&str]| lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let who = |host: &str, say: &dyn Fn(&str, u8) -> String| {
            [(48, 0), (32, 0), (24, 1), (16, 2), (12, 2), (12, 3)]
                .map(|(most, short)| match host {
                    "" => say("Sidan", short),
                    host => say(&host_tail(host, most), short),
                })
                .to_vec()
        };
        match *self {
            Ask::Capability(host, cap) => (
                who(host, &|site, short| match short {
                    0 => format!("{site} vill använda {} ({cap}).", cap_label(cap)),
                    1 => format!("{site}: {} ({cap})?", cap_label(cap)),
                    _ => format!("{site}: {cap}?"),
                }),
                own(&[
                    "Ett ja gäller sajten tills du tar tillbaka det i adressfältet.",
                    "Ett ja gäller tills du tar tillbaka det.",
                    "Gäller tills du ångrar dig.",
                ]),
            ),
            Ask::Unconfirmed(host) => (
                who(host, &|site, short| match short {
                    0 => format!("Utgivaren av {site} är inte bekräftad."),
                    1 => format!("Obekräftad utgivare: {site}."),
                    _ => format!("Obekräftad: {site}."),
                }),
                own(&[
                    "Får sidor därifrån skicka och ta emot data från sin server?",
                    "Får sidan skicka och ta emot data från sin server?",
                    "Får sidan nå sin server?",
                ]),
            ),
            Ask::ClearStorage(origin) => (
                who(
                    origin.strip_prefix("vy://").unwrap_or(origin),
                    &|site, short| match short {
                        0 => format!("Rensa allt som vy://{site} har sparat?"),
                        _ => format!("Rensa {site}?"),
                    },
                ),
                own(&["Det går inte att ångra."]),
            ),
            Ask::Identity {
                host,
                name,
                service,
                unconfirmed,
            } => (
                who(host, &|site, short| id_asks(site, unconfirmed, short)),
                vec![
                    format!(
                        "Den får ditt namn ({name}), ditt kontonummer och din ID-tjänst ({service})."
                    ),
                    format!("Den får: namn ({name}), kontonummer, ID-tjänst."),
                    format!("Namn ({name}), konto, ID-tjänst."),
                    // What the site is told, without the name itself: for
                    // the longest name in the narrowest window.
                    "Namn, kontonummer, ID-tjänst.".to_string(),
                ],
            ),
            Ask::Login { host, unconfirmed } => (
                who(host, &|site, short| id_asks(site, unconfirmed, short)),
                own(&[
                    "Du är inte inloggad med Vy-ID: logga in och svara sedan, eller säg nej.",
                    "Du är inte inloggad med Vy-ID.",
                    "Inte inloggad.",
                ]),
            ),
            Ask::Messaging {
                host,
                name,
                service,
                unconfirmed,
                sealed: true,
            } => (
                who(host, &|site, short| msg_asks(site, unconfirmed, short)),
                vec![
                    format!(
                        "Den får veta vem du är ({name}, {service}). Nycklarna stannar här och sidan ser aldrig texten i breven."
                    ),
                    format!("Den får veta vem du är ({name}). Sidan ser aldrig texten."),
                    format!("Den får veta att du är {name}, inte breven."),
                    "Den ser vem du är, inte breven.".to_string(),
                ],
            ),
            Ask::Messaging {
                host,
                name,
                service,
                unconfirmed,
                sealed: false,
            } => (
                who(host, &|site, short| msg_asks(site, unconfirmed, short)),
                vec![
                    format!(
                        "Den får veta vem du är ({name}, {service}) och läser breven i klartext. Nycklarna stannar här."
                    ),
                    format!("Den får veta vem du är ({name}) och läser breven."),
                    format!("Den får veta att du är {name} och läser breven."),
                    "Den ser vem du är och breven.".to_string(),
                ],
            ),
            Ask::Copy { host } => (
                who(host, &|site, short| match short {
                    0 => format!("{site} vill kopiera ett brev till urklippet."),
                    1 => format!("{site}: kopiera ett brev?"),
                    _ => format!("{site}: kopiera?"),
                }),
                own(&[
                    "Texten hamnar i urklippet, där andra program kan läsa den.",
                    "Andra program kan läsa urklippet.",
                    "Andra program kan läsa den.",
                ]),
            ),
            Ask::Forward {
                host,
                from: (f, fs),
                to: (t, ts),
                via,
            } => (
                // For a forward the user got, who sent it beside the site:
                // the first account is only its word.
                who(host, &|site, short| match (via, short) {
                    (None, 0) => format!("{site} vill skicka ett brev vidare."),
                    (None, 1) => format!("{site}: skicka vidare?"),
                    (None, _) => format!("{site}: vidare?"),
                    (Some((v, vs)), 0) => {
                        format!("{site} vill skicka vidare ett brev som {v} hos {vs} skickade.")
                    }
                    (Some((v, vs)), 1) => format!("{site}: vidare, skickat av {v} hos {vs}?"),
                    (Some((v, _)), _) => format!("{site}: skickat av {v}?"),
                }),
                [(32, 0), (24, 1), (16, 2), (12, 2)]
                    .map(|(most, short)| {
                        let (fs, ts) = (host_tail(fs, most), host_tail(ts, most));
                        match short {
                            0 => format!("{t} hos {ts} får brevet från {f} hos {fs}, vidarebefordrat av dig."),
                            1 => format!("Till {t} hos {ts}: från {f} hos {fs}, vidarebefordrat."),
                            _ => format!("{f} hos {fs} till {t} hos {ts}."),
                        }
                    })
                    .to_vec(),
            ),
            Ask::MsgLogin { host, unconfirmed } => (
                who(host, &|site, short| msg_asks(site, unconfirmed, short)),
                own(&[
                    "Du är inte inloggad med Vy-ID: logga in och svara sedan, eller säg nej.",
                    "Du är inte inloggad med Vy-ID.",
                    "Inte inloggad.",
                ]),
            ),
            Ask::Peer {
                host,
                name,
                service,
                changed,
            } => (
                who(host, &|site, short| match (changed, short) {
                    (false, 0) => format!("{site} vill skicka ett brev till {name}."),
                    (false, 1) => format!("{site}: brev till {name}?"),
                    (false, _) => format!("{site}: brev?"),
                    (true, 0) => format!("{site}: {name} har en ny nyckel."),
                    (true, 1) => format!("{site}: ny nyckel för {name}."),
                    (true, _) => format!("{site}: ny nyckel."),
                }),
                if changed {
                    vec![
                        format!(
                            "Kontot {name} hos {service} har en annan nyckel än förut. Skicka ändå?"
                        ),
                        format!("{name} ({service}) har bytt nyckel. Skicka ändå?"),
                        "Nyckeln är en annan än förut.".to_string(),
                    ]
                } else {
                    vec![
                        format!("Kontot {name} hos {service}. Du har inte skrivit till det härifrån förut."),
                        format!("{name} hos {service}, första brevet."),
                        format!("{name}, första brevet."),
                        "Första brevet.".to_string(),
                    ]
                },
            ),
        }
    }

    /// The two answers: the one that does it and the one that does not.
    pub fn answers(&self) -> (&'static str, &'static str) {
        match self {
            Ask::Capability(..)
            | Ask::Unconfirmed(_)
            | Ask::Identity { .. }
            | Ask::Messaging { .. } => ("Tillåt", "Neka"),
            Ask::Peer { .. } | Ask::Forward { .. } => ("Skicka", "Avbryt"),
            Ask::Copy { .. } => ("Kopiera", "Avbryt"),
            Ask::Login { .. } | Ask::MsgLogin { .. } => ("Logga in", "Nej"),
            Ask::ClearStorage(_) => ("Rensa", "Avbryt"),
        }
    }
}

/// Who asks who the user is, as the first line of the question says it.
fn id_asks(site: &str, unconfirmed: bool, short: u8) -> String {
    match (unconfirmed, short) {
        (false, 0) => format!("{site} vill veta vem du är."),
        (false, 3) => format!("{site} frågar."),
        (false, _) => format!("{site} frågar vem du är."),
        (true, 0) => format!("Obekräftad utgivare: {site} vill veta vem du är."),
        (true, 1) => format!("Obekräftad: {site} frågar vem du är."),
        (true, 2) => format!("Obekräftad: {site} frågar."),
        (true, _) => format!("Obekräftad: {site}"),
    }
}

/// Who asks for Brev, as the first line of the question says it
/// (SPEC-11.3.11): the site, and that it would send and receive letters
/// in the user's name; and, for a publisher DNS does not confirm, that it
/// is not confirmed, in every wording (SPEC-J.2.1, SPEC-7.4.7).
fn msg_asks(site: &str, unconfirmed: bool, short: u8) -> String {
    match (unconfirmed, short) {
        (false, 0) => format!("{site} vill skicka och ta emot krypterade brev i ditt namn."),
        (false, 1) => format!("{site}: krypterade brev i ditt namn?"),
        (false, 3) => format!("{site} frågar."),
        (false, _) => format!("{site}: brev?"),
        (true, 0) => {
            format!("Obekräftad utgivare: {site} vill skicka och ta emot brev i ditt namn.")
        }
        (true, 1) => format!("Obekräftad: {site}: brev i ditt namn?"),
        (true, 2) => format!("Obekräftad: {site}: brev?"),
        (true, _) => format!("Obekräftad: {site}"),
    }
}

/// An address as its field shows it while nobody edits it, in `room`:
/// whole when it has room; else its host before anything of its path;
/// else the host by its end ([`host_tail`]), which is the part that says
/// whose the site is (review 0069:5). Cut from the start, a long name
/// would show the part anybody can choose.
fn address_shown(text: &mut TextEngine, style: u16, address: &str, room: f32) -> String {
    let mut fits = |s: &str| text.measure(style, 0.0, s).map_or(0.0, |m| m.w) <= room;
    let Some(rest) = address.strip_prefix("vy://").filter(|_| !fits(address)) else {
        return address.to_string();
    };
    let host = rest.split('/').next().unwrap_or(rest);
    let cut = format!("vy://{host}/…");
    if fits(&cut) {
        return cut;
    }
    // The host by its end, and with no room for that, without "vy://".
    let ends = |lead: &'static str| {
        (8..host.chars().count())
            .rev()
            .map(move |most| format!("{lead}{}", host_tail(host, most)))
    };
    ends("vy://")
        .chain(ends(""))
        .find(|s| fits(s))
        .unwrap_or_else(|| host_tail(host, 8))
}

/// A site's host as a question names it, in about `most` characters:
/// whole, or "…" and its end from a dot on, at least its last two
/// labels. The end of a host says whose it is (review 0069:5), and only
/// whole labels do: cut inside one, `xxxxbank.test` would read as a
/// site of `bank.test` (review 0070:2). When the last two labels have no
/// room, the last but one is shown by its start, `xxxx….test`, and with
/// no room for that the last alone, whole, whatever `most` is: never
/// the start of the name, which anybody chooses (review 0071:2).
pub fn host_tail(host: &str, most: usize) -> String {
    let len = |s: &str| s.chars().count();
    if len(host) <= most {
        return host.to_string();
    }
    let mut ends = host.match_indices('.').map(|(at, _)| &host[at..]);
    if let Some(end) = ends.find(|e| len(e) < most && e.matches('.').count() > 1) {
        return format!("…{end}");
    }
    let start = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    let Some((rest, last)) = host.rsplit_once('.') else {
        // One label: by its end.
        let cut = len(host) - most.saturating_sub(1);
        return format!("…{}", host.chars().skip(cut).collect::<String>());
    };
    let (lead, label) = match rest.rsplit_once('.') {
        Some((_, label)) => ("….", label),
        None => ("", rest),
    };
    match most.checked_sub(len(lead) + len(last) + 3) {
        Some(n) => format!("{lead}{}….{last}", start(label, n + 1)),
        None => format!("….{last}"),
    }
}

/// The marker of a page whose 3D world is left out for want of a GPU
/// (SPEC-11.3.4).
pub const NEEDS_GPU: &str = "3D: behöver grafikkort";
/// The marker of a page whose 3D world is left out because this graphics
/// card takes too long over it (SPEC-11.3.4).
pub const TOO_SLOW: &str = "3D: för tung för grafikkortet";

/// The marker while the mouse is locked for the page (SPEC-E.2.5): it
/// stands in the address field, where the page cannot draw, and says how
/// to get out.
pub const LOCKED: &str = "musen är låst · Esc släpper";

/// The marker while what the user types goes to a box of the client's in
/// the page (SPEC-K.4.1, SPEC-11.3.13): it stands in the address field,
/// where the page cannot draw, and a box a page drew itself has none.
pub const SEALED_BOX: &str = "förseglad ruta: sidan ser inte det du skriver";
/// [`SEALED_BOX`] where the address would have too little room for it.
pub const SEALED_BOX_SHORT: &str = "förseglad ruta";

/// The marker for a few seconds after the window held back a paste, or a
/// text of the input method, that is a letter the client copied
/// (SPEC-K.2.11, SPEC-11.3.13).
pub const WITHHELD: &str = "Vy klistrar inte in ett kopierat brev i en sida";
/// [`WITHHELD`] where the address would have too little room for it.
pub const WITHHELD_SHORT: &str = "kopierat brev klistras inte in";
/// The marker for a few seconds after Ctrl+C put the user's selection in
/// a letter in the clipboard (SPEC-K.4.3, SPEC-11.3.13).
pub const COPIED: &str = "Kopierat ur ett brev";
/// [`COPIED`] where the address would have too little room for it.
pub const COPIED_SHORT: &str = "kopierat brev";

/// The marker after a first Ctrl+W on a tab whose page has held the mouse
/// lock (SPEC-11.3.7): a second press closes it.
pub const CLOSE_AGAIN: &str = "Ctrl+W igen stänger fliken";

/// The markers of a page that sounds (SPEC-F.2.8): they stand in the
/// address field, where the page cannot draw, and say how the user
/// silences the tab and lets it sound again. A click on the marker does
/// the same.
pub const SOUNDS: &str = "ljud · Ctrl+M tystar";

/// [`SOUNDS`] of a tab the user hears `volume` hundredths of: the wheel
/// over the marker, or Ctrl+Shift with comma and full stop, changes it.
fn sound_label(silenced: bool, volume: u8) -> String {
    match volume {
        _ if silenced => SILENCED.into(),
        100 => SOUNDS.into(),
        v => format!("ljud {v} % · Ctrl+M tystar"),
    }
}

/// See [`SOUNDS`].
pub const SILENCED: &str = "tystad · Ctrl+M";

/// The marker after Ctrl+Shift+M: how the user has said they listen
/// (SPEC-11.3.15).
pub fn listens(listening: vy_audio::Listening) -> &'static str {
    match listening {
        vy_audio::Listening::Headphones => "ljud för hörlurar · Ctrl+Skift+M",
        vy_audio::Listening::Speakers => "ljud för högtalare · Ctrl+Skift+M",
        vy_audio::Listening::Mono => "ljud i mono · Ctrl+Skift+M",
    }
}

/// Everything the chrome draws from.
#[derive(Clone, Debug)]
pub struct View<'a> {
    /// Window width in logical pixels.
    pub width: f32,
    /// Window height in logical pixels.
    pub height: f32,
    /// The tabs in order.
    pub tabs: &'a [TabInfo],
    /// Index of the active tab.
    pub active: usize,
    /// The address field.
    pub address: &'a AddressField,
    /// Back is possible.
    pub can_back: bool,
    /// Forward is possible.
    pub can_forward: bool,
    /// The page runs in restricted mode (SPEC-7.4.3).
    pub restricted: bool,
    /// Why, short and in Swedish (`page::restriction_reason`), shown after
    /// the marker as "begränsat läge: <why>" while the address keeps
    /// [`MIN_ADDRESS_ROOM`]; `None` shows the marker alone.
    pub restriction: Option<&'a str>,
    /// The OS sandbox of the tab's process is not whole (SPEC-9.1.3): its
    /// marker ("sandlåda: delvis", "sandlåda: av"); the detail is in the
    /// tab's log.
    pub sandbox: Option<&'a str>,
    /// The page has no semantic tree (SPEC-10.4.1).
    pub inaccessible: bool,
    /// The page's 3D layer was left out of its last frame for want of a
    /// GPU (SPEC-11.3.4): the marker [`NEEDS_GPU`].
    pub needs_gpu: bool,
    /// It is left out because the GPU takes too long over it: the marker
    /// [`TOO_SLOW`].
    pub too_slow: bool,
    /// The mouse is locked for the page (SPEC-E.2.5): the marker
    /// [`LOCKED`], first from the right.
    pub locked: bool,
    /// What the user types goes to a box of the client's (SPEC-K.4.1):
    /// the marker [`SEALED_BOX`], after the lock's.
    pub sealed_box: bool,
    /// A copied letter was held back from the page, or the user's
    /// selection in a letter was copied: the marker [`WITHHELD`] or
    /// [`COPIED`], long and short, first from the right.
    pub withheld: Option<[&'static str; 2]>,
    /// A first Ctrl+W waits for a second (SPEC-11.3.7): the marker
    /// [`CLOSE_AGAIN`], first from the right.
    pub close_again: bool,
    /// Something of the page's sounds now (SPEC-F.2.8): `Some(true)`
    /// when the user has silenced the tab, the marker [`SILENCED`];
    /// `Some(false)` when it is heard, [`SOUNDS`].
    pub sound: Option<bool>,
    /// How much of the tab the user hears, in hundredths.
    pub volume: u8,
    /// The user just said how they listen: the marker [`listens`].
    pub listening: Option<vy_audio::Listening>,
    /// The page is loading (the bar under the address row).
    pub loading: bool,
    /// Capabilities requested by the page: name and whether granted (SPEC-9.2.1).
    pub badges: &'a [(&'static str, bool)],
    /// What the user is being asked: about a capability (SPEC-8.2.3),
    /// whether to clear the page's storage, or who they are to a page
    /// (SPEC-G.2.1).
    pub ask: Option<Ask<'a>>,
    /// The page area's content.
    pub page: PageView<'a>,
    /// Font scale of the page (Ctrl+Plus/Minus); shown when not 1.
    pub zoom: f32,
    /// The find bar is open (Ctrl+F).
    pub find: bool,
    /// The devtools panel is open (F12): it takes the right of the
    /// window beside the page area.
    pub devtools: bool,
    /// The account button right of the address field (SPEC-G.2.5): its
    /// words, [`ACCOUNT_NOBODY`] or who is logged in. `None` is a client
    /// that holds no identity (headless): no button.
    pub account: Option<&'a str>,
    /// The account panel is open: `Some(true)` with the login form,
    /// `Some(false)` with who is logged in.
    pub panel: Option<bool>,
    /// The window is in full screen (SPEC-11.3.9).
    pub fullscreen: bool,
    /// In full screen with the mouse locked and nothing of the shell's
    /// open: the page's host. The rows give way to the page, and only
    /// the line at the top stands ([`bare_line`]).
    pub bare: Option<&'a str>,
}

/// The line at the top of a window in full screen whose rows have given
/// way to the page (SPEC-11.3.9): the page's host, that the mouse is
/// locked (SPEC-E.2.5), whether the page sounds (SPEC-F.2.8), and that it
/// runs in restricted mode.
pub fn bare_line(host: &str, sound: Option<bool>, restricted: bool) -> String {
    format!("{host} · {}", bare_marks(sound, restricted))
}

/// What the line says besides the host: always whole (granskning 0073:2).
fn bare_marks(sound: Option<bool>, restricted: bool) -> String {
    let mut marks = LOCKED.to_string();
    if let Some(silenced) = sound {
        marks += " · ";
        marks += if silenced { SILENCED } else { SOUNDS };
    }
    if restricted {
        marks += " · begränsat läge";
    }
    marks
}

/// The line drawn by itself, over the page ([`bare_line`]).
pub fn draw_bare(text: &mut TextEngine, styles: &Styles, line: &str) -> (Vec<u8>, f32, f32) {
    // Square, unlike the marks in the rows: what it is drawn into is its
    // own size, and corners left out would be white over the page.
    let size = text.measure(styles.small, 0.0, line).unwrap_or_default();
    let (w, h) = (size.w + 14.0, 22.0);
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    let _ = dl.rect(0.0, 0.0, w, h, 0.0, RULE);
    let _ = dl.rect(1.0, 1.0, w - 2.0, h - 2.0, 0.0, PAPER);
    let _ = dl.text(7.0, (h - size.h) / 2.0, 0.0, styles.small, line.as_bytes());
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), w, h)
}

/// The account button's words when nobody is logged in.
pub const ACCOUNT_NOBODY: &str = "Vy-ID: logga in";

/// The account button's words for who is logged in.
pub fn account_label(name: &str) -> String {
    format!("Vy-ID: {name}")
}

/// The account panel's height: the tab strip and the address row. It
/// lies over both from edge to edge, where no page ever draws, so that
/// no page can paint a panel where the shell's stands, and a password is
/// never typed in a page's area (SPEC-G.2.5; review 0070:9). The same
/// with the form and with who is logged in.
pub const PANEL_H: f32 = TAB_STRIP_H + ADDRESS_H;

/// What the account panel shows.
#[derive(Clone, Copy, Debug)]
pub enum PanelView<'a> {
    /// The login form.
    Form {
        /// The ID service's host.
        service: &'a AddressField,
        /// The account's name.
        name: &'a AddressField,
        /// How many characters of password are typed.
        password_chars: usize,
        /// The password field has the keys.
        password_focused: bool,
        /// The site whose page asked, when a page's request opened the
        /// panel.
        asked_by: Option<&'a str>,
        /// What the last try said, or what is going on.
        note: &'a str,
        /// A login is being worked on: the buttons wait.
        busy: bool,
    },
    /// Who is logged in.
    Who {
        /// The account's name.
        name: &'a str,
        /// The ID service's host.
        service: &'a str,
        /// The account's number, as a person reads it.
        account: &'a str,
        /// What is wrong with the account, when its service gives it no
        /// certificate; else empty.
        note: &'a str,
    },
}

/// Where the parts of the account panel are, in its own coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanelParts {
    /// The service's field, the name's and the password's (the form).
    pub fields: [Rect; 3],
    /// "Logga in" (the form).
    pub login: Rect,
    /// "Skapa konto" (the form).
    pub register: Rect,
    /// "Logga ut" (who is logged in).
    pub logout: Rect,
    /// "Avbryt" or "Stäng".
    pub close: Rect,
}

/// The parts of a panel `w` wide, with the form or without. The buttons
/// stand in its first line, from the right, and the service's field
/// before them; the name's field and the password's in its second line,
/// each under its name, and not under where the answers of a question
/// stand ([`dialog_buttons`]): what the pointer is on when the panel
/// goes is never an answer (review 0071:4).
pub fn panel_parts(w: f32, form: bool) -> PanelParts {
    let button = |right: f32, bw: f32| Rect::new(w - right - bw, 5.0, bw, 26.0);
    let close = button(8.0, 60.0);
    if !form {
        return PanelParts {
            logout: button(74.0, 76.0),
            close,
            ..PanelParts::default()
        };
    }
    let login = button(168.0, 70.0);
    let room = (w - 198.0).max(90.0);
    let name = (room * 0.58).floor();
    PanelParts {
        fields: [
            Rect::new(94.0, 6.0, (login.x - 102.0).max(40.0), 24.0),
            Rect::new(8.0, 50.0, name, 24.0),
            Rect::new(14.0 + name, 50.0, room - name, 24.0),
        ],
        login,
        register: button(74.0, 88.0),
        logout: Rect::default(),
        close,
    }
}

/// `s` in at most two lines of `room`, broken at a space; the second is
/// cut when it has no room either.
fn two_lines(text: &mut TextEngine, style: u16, s: &str, room: f32) -> (String, String) {
    let mut fits = |s: &str| text.measure(style, 0.0, s).map_or(0.0, |m| m.w) <= room;
    if fits(s) {
        return (s.to_string(), String::new());
    }
    let at = s
        .match_indices(' ')
        .map(|(at, _)| at)
        .filter(|at| fits(&s[..*at]))
        .last()
        .unwrap_or(0);
    (
        s[..at].to_string(),
        fit(text, style, s[at..].trim_start(), room),
    )
}

/// A host as a field that is not being edited shows it in `room`: whole,
/// or by its end ([`host_tail`]).
fn host_shown(text: &mut TextEngine, style: u16, host: &str, room: f32) -> String {
    let mut fits = |s: &str| text.measure(style, 0.0, s).map_or(0.0, |m| m.w) <= room;
    if fits(host) {
        return host.to_string();
    }
    (8..host.chars().count())
        .rev()
        .map(|most| host_tail(host, most))
        .find(|s| fits(s))
        .unwrap_or_else(|| host_tail(host, 8))
}

/// The account panel (SPEC-G.2.5) `width` wide: its own display list,
/// `(bytes, width, height)` in logical pixels, composited over the tab
/// strip and the address row. Opaque, and where no page ever draws: this
/// is where a password is typed. The password is drawn as one dot for
/// each character and nothing else of it is here.
pub fn draw_panel(
    text: &mut TextEngine,
    styles: &Styles,
    view: &PanelView<'_>,
    width: f32,
) -> (Vec<u8>, f32, f32) {
    let form = matches!(view, PanelView::Form { .. });
    let (w, h) = (width.max(1.0), PANEL_H);
    let parts = panel_parts(w, form);
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    // Stone, as the tab strip: the client's ground, never a page's.
    let _ = dl.rect(0.0, 0.0, w, h, 0.0, STONE);
    let _ = dl.rect(0.0, h - 1.0, w, 1.0, 0.0, DIM);
    // A line of text from `at`, cut at `to`; nothing for no text.
    let line =
        |dl: &mut DisplayList, text: &mut TextEngine, style: u16, at: (f32, f32, f32), s: &str| {
            if !s.is_empty() {
                let s = fit(text, style, s, (at.2 - at.0).max(20.0));
                let _ = dl.text(at.0, at.1, 0.0, style, s.as_bytes());
            }
        };
    let plain = |dl: &mut DisplayList, text: &mut TextEngine, r: Rect, s: &str| {
        button(dl, text, styles, r, s, false);
    };
    match *view {
        PanelView::Who {
            name,
            service,
            account,
            note,
        } => {
            let who = format!("Inloggad som {name}");
            let to = parts.logout.x - 8.0;
            line(&mut dl, text, styles.ui_bold, (10.0, 9.0, to), &who);
            let whose = format!("{service} · konto {account}");
            line(
                &mut dl,
                text,
                styles.small_muted,
                (10.0, 30.0, w - 10.0),
                &whose,
            );
            // What is wrong with the account, in two lines when one has
            // no room: it says what to do.
            let style = styles.small_restricted;
            let (first, second) = two_lines(text, style, note, w - 20.0);
            line(&mut dl, text, style, (10.0, 45.0, w), &first);
            line(&mut dl, text, style, (10.0, 59.0, w), &second);
            plain(&mut dl, text, parts.logout, "Logga ut");
            plain(&mut dl, text, parts.close, "Stäng");
        }
        PanelView::Form {
            service,
            name,
            password_chars,
            password_focused,
            asked_by,
            note,
            busy,
        } => {
            line(
                &mut dl,
                text,
                styles.ui_bold,
                (10.0, 9.0, 92.0),
                "Vy-ID hos",
            );
            // At the right of the second line, where no field stands:
            // what is going on, or who asked.
            let why = match asked_by {
                _ if busy => "Frågar tjänsten …".to_string(),
                Some(host) => format!("{} frågar.", host_tail(host, 16)),
                None => String::new(),
            };
            let from = parts.fields[2].right() + 10.0;
            line(
                &mut dl,
                text,
                styles.small_muted,
                (from, 55.0, w - 8.0),
                &why,
            );
            // What the last try said stands over the fields, from edge
            // to edge, in place of their names: it is read whole.
            if !note.is_empty() {
                let style = if busy {
                    styles.small_muted
                } else {
                    styles.small_restricted
                };
                line(&mut dl, text, style, (8.0, 35.0, w - 8.0), note);
            }
            let line_h = 13.0 * vy_render::text::LINE_HEIGHT_FACTOR;
            let labels = ["", "Namn", "Lösenord (bara här)"];
            for (i, f) in parts.fields.iter().enumerate() {
                if note.is_empty() && i > 0 {
                    let label = fit(text, styles.small_muted, labels[i], f.w);
                    let _ = dl.text(f.x, f.y - 15.0, 0.0, styles.small_muted, label.as_bytes());
                }
                let _ = dl.rect(f.x, f.y, f.w, f.h, 3.0, DIM);
                let _ = dl.rect(f.x + 1.0, f.y + 1.0, f.w - 2.0, f.h - 2.0, 2.0, PAPER);
                let (tx, room) = (f.x + 6.0, f.w - 12.0);
                let ty = f.y + (f.h - line_h) / 2.0;
                let _ = dl.clip_push(tx, f.y + 1.0, room, f.h - 2.0, 0.0);
                // A field with the keys follows its caret; one without
                // them shows a host by its end.
                let (shown, caret, selection) = match [Some(service), Some(name), None][i] {
                    Some(field) if field.focused() => {
                        let at = text.caret(styles.ui, field.text(), field.caret());
                        let caret = at.map_or(0.0, |c| c.0);
                        (field.text().to_string(), Some(caret), field.selection())
                    }
                    Some(field) => (host_shown(text, styles.ui, field.text(), room), None, None),
                    None => {
                        // One dot for each character: all that is ever
                        // drawn of a password.
                        let dots = "•".repeat(password_chars);
                        let end = text.measure(styles.ui, 0.0, &dots).map_or(0.0, |m| m.w);
                        (dots, password_focused.then_some(end), None)
                    }
                };
                let tx = tx - caret.map_or(0.0, |c| (c + 2.0 - room).max(0.0));
                if let Some((a, b)) = selection {
                    let x0 = text.caret(styles.ui, &shown, a).map_or(0.0, |c| c.0);
                    let x1 = text.caret(styles.ui, &shown, b).map_or(0.0, |c| c.0);
                    let _ = dl.rect(tx + x0, ty, x1 - x0, line_h, 2.0, SELECTION);
                }
                let _ = dl.text(tx, ty, 0.0, styles.ui, shown.as_bytes());
                if let Some(c) = caret {
                    let _ = dl.rect(tx + c, ty + 1.0, 1.0, line_h - 2.0, 0.0, INK);
                }
                let _ = dl.clip_pop();
            }
            button(&mut dl, text, styles, parts.login, "Logga in", !busy);
            plain(&mut dl, text, parts.register, "Skapa konto");
            plain(&mut dl, text, parts.close, "Avbryt");
        }
    }
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), w, h)
}

/// Where everything ended up, for hit testing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Height of the chrome above the page area.
    pub chrome_h: f32,
    /// The page area.
    pub page: Rect,
    /// Each tab's rectangle and its close button.
    pub tabs: Vec<(TabId, Rect, Rect)>,
    /// The new-tab button.
    pub new_tab: Rect,
    /// Back.
    pub back: Rect,
    /// Forward.
    pub forward: Rect,
    /// Reload.
    pub reload: Rect,
    /// The address field.
    pub address: Rect,
    /// Where the address text starts and its style, for caret placement.
    pub address_text_x: f32,
    /// How far a field with the keys has moved its text to the left to
    /// keep the caret in it.
    pub address_shift: f32,
    /// Capability badges: name and rectangle; a click revokes or re-grants.
    pub badges: Vec<(&'static str, Rect)>,
    /// The "mouse is locked" marker, while it shows (SPEC-E.2.5).
    pub locked: Option<Rect>,
    /// The marker of a box of the client's that has the keys, while it
    /// shows (SPEC-11.3.13).
    pub sealed_box: Option<Rect>,
    /// The marker that a copied letter was held back, or one copied, while
    /// it shows, and its words.
    pub withheld: Option<(Rect, &'static str)>,
    /// The button at the right of the tab strip that goes to full screen
    /// and back (SPEC-11.3.9).
    pub fullscreen: Rect,
    /// In full screen with the rows given way to the page: the line at
    /// the top over the page, and what it says ([`bare_line`]).
    pub bare: Option<(Rect, String)>,
    /// The marker of a page that sounds, while it shows (SPEC-F.2.8): a
    /// click silences the tab or lets it sound again.
    pub sound: Option<Rect>,
    /// The question ([`Ask`]), over the address row.
    pub dialog: Option<Rect>,
    /// The answer that does it: "Tillåt" in a capability question,
    /// "Rensa" in the question about the page's storage.
    pub allow: Option<Rect>,
    /// The answer that does not: "Neka", "Avbryt".
    pub deny: Option<Rect>,
    /// "Öppna externt" in an error view.
    pub external: Option<Rect>,
    /// "Ladda om" in the view of a page that stopped.
    pub reload_page: Option<Rect>,
    /// "Rensa sidans lagring" in the view of a page that stopped.
    pub clear_storage: Option<Rect>,
    /// The find bar, over the top right of the page area: what is under
    /// it is the shell's.
    pub find: Option<Rect>,
    /// The find bar's text field.
    pub find_field: Option<Rect>,
    /// Previous match.
    pub find_prev: Option<Rect>,
    /// Next match.
    pub find_next: Option<Rect>,
    /// Close the bar.
    pub find_close: Option<Rect>,
    /// The devtools panel (F12), right of the page area.
    pub devtools: Option<Rect>,
    /// The account button, right of the address field (SPEC-G.2.5).
    pub account: Option<Rect>,
    /// The account panel, over the top right of the page area: what is
    /// under it is the shell's.
    pub panel: Option<Rect>,
    /// Its parts, in window coordinates.
    pub panel_parts: PanelParts,
    /// In an empty tab: the field in the middle, a click on which gives
    /// the address field the keys.
    pub welcome_field: Option<Rect>,
    /// In an empty tab: each of [`SHORTCUTS`], in their order.
    pub shortcuts: Vec<Rect>,
}

/// What a point in the devtools panel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevHit {
    /// A pane's tab.
    Pane(Pane),
    /// Line `n` of the pane's lines.
    Line(usize),
}

/// The chrome's text styles, registered once per text engine.
#[derive(Clone, Copy, Debug)]
pub struct Styles {
    ui: u16,
    ui_bold: u16,
    small: u16,
    small_muted: u16,
    small_restricted: u16,
    on: u16,
    small_white: u16,
    address: u16,
    address_muted: u16,
    title: u16,
    body: u16,
    heading1: u16,
    heading2: u16,
    heading3: u16,
    mono: u16,
    mono_strong: u16,
    mono_button: u16,
    page_muted: u16,
    tab: u16,
    tab_on: u16,
    glyph: u16,
    key: u16,
    hero: u16,
    lead: u16,
    field: u16,
    field_hint: u16,
    tile: u16,
}

impl Styles {
    /// The address field's style, for caret placement.
    pub fn address(&self) -> u16 {
        self.address
    }

    /// Register the chrome's styles in `text`.
    pub fn register(text: &mut TextEngine) -> Styles {
        let mut s = |size: f32, w: i32, color: u32| {
            text.style(font::UI, size, w, color)
                .expect("the chrome's styles fit the table")
        };
        Styles {
            ui: s(13.0, weight::NORMAL, INK),
            ui_bold: s(13.0, weight::BOLD, INK),
            small: s(12.0, weight::NORMAL, INK),
            small_muted: s(12.0, weight::NORMAL, MUTED),
            small_restricted: s(12.0, weight::BOLD, RESTRICTED),
            on: s(12.0, weight::NORMAL, ACCENT),
            small_white: s(12.0, weight::BOLD, PAPER),
            address: s(14.0, weight::NORMAL, INK),
            address_muted: s(14.0, weight::NORMAL, MUTED),
            title: s(22.0, weight::BOLD, INK),
            body: s(15.0, weight::NORMAL, INK),
            heading1: s(26.0, weight::BOLD, INK),
            heading2: s(20.0, weight::BOLD, INK),
            heading3: s(16.0, weight::BOLD, INK),
            page_muted: s(14.0, weight::NORMAL, MUTED),
            tab: s(13.0, weight::NORMAL, MUTED),
            tab_on: s(13.0, weight::BOLD, INK),
            glyph: s(17.0, weight::NORMAL, INK),
            key: s(12.0, weight::BOLD, INK),
            hero: s(HERO, weight::BOLD, INK),
            lead: s(17.0, weight::NORMAL, MUTED),
            field: s(20.0, weight::NORMAL, INK),
            field_hint: s(20.0, weight::NORMAL, MUTED),
            tile: s(17.0, weight::BOLD, INK),
            mono: text
                .style(font::MONO, 11.0, weight::NORMAL, INK)
                .expect("the chrome's styles fit the table"),
            mono_strong: text
                .style(font::MONO, 11.0, weight::BOLD, INK)
                .expect("the chrome's styles fit the table"),
            mono_button: text
                .style(font::MONO, 11.0, weight::NORMAL, ACCENT)
                .expect("the chrome's styles fit the table"),
        }
    }
}

/// Text cut to fit `max_w`, with an ellipsis when cut.
fn fit(text: &mut TextEngine, style: u16, s: &str, max_w: f32) -> String {
    let width = |text: &mut TextEngine, s: &str| text.measure(style, 0.0, s).map_or(0.0, |m| m.w);
    if width(text, s) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        n -= 1;
        let candidate: String = chars[..n].iter().collect::<String>() + "…";
        if width(text, &candidate) <= max_w {
            return candidate;
        }
    }
    "…".into()
}

/// A line of text vertically centred in `r`.
fn centred_text(dl: &mut DisplayList, text: &mut TextEngine, style: u16, r: Rect, s: &str) {
    let size = text.measure(style, 0.0, s).unwrap_or_default();
    let y = r.y + (r.h - size.h) / 2.0;
    let _ = dl.text(r.x, y, 0.0, style, s.as_bytes());
}

/// A line of text centred both ways in `r`.
fn centred_both(dl: &mut DisplayList, text: &mut TextEngine, style: u16, r: Rect, s: &str) {
    let size = text.measure(style, 0.0, s).unwrap_or_default();
    let x = r.x + (r.w - size.w) / 2.0;
    let y = r.y + (r.h - size.h) / 2.0;
    let _ = dl.text(x, y, 0.0, style, s.as_bytes());
}

/// A mark: a small label of `style` at `(x, y)` with height `h`, in a
/// hairline of `edge` on paper, or filled with it when `filled`; returns
/// its rectangle.
fn pill(
    dl: &mut DisplayList,
    text: &mut TextEngine,
    style: u16,
    (edge, filled): (u32, bool),
    at: (f32, f32, f32),
    s: &str,
) -> Rect {
    let (x, y, h) = at;
    let size = text.measure(style, 0.0, s).unwrap_or_default();
    let r = Rect::new(x, y, size.w + 14.0, h);
    let _ = dl.rect(r.x, r.y, r.w, r.h, 3.0, edge);
    if !filled {
        let _ = dl.rect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, 2.0, PAPER);
    }
    let ty = r.y + (h - size.h) / 2.0;
    let _ = dl.text(r.x + 7.0, ty, 0.0, style, s.as_bytes());
    r
}

/// A button at `r`: the accent with white words for the answer that does
/// it, else paper in the edge of a control.
fn button(
    dl: &mut DisplayList,
    text: &mut TextEngine,
    styles: &Styles,
    r: Rect,
    s: &str,
    primary: bool,
) {
    let (edge, ground, style) = if primary {
        (ACCENT, ACCENT, styles.small_white)
    } else {
        (DIM, PAPER, styles.small)
    };
    let _ = dl.rect(r.x, r.y, r.w, r.h, 3.0, edge);
    let _ = dl.rect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, 2.0, ground);
    centred_both(dl, text, style, r, s);
}

/// Draw the chrome for `view` into a display list; `styles` must come
/// from the same `text`.
pub fn draw(view: &View<'_>, text: &mut TextEngine, styles: &Styles) -> (Vec<u8>, Layout) {
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    let mut layout = Layout::default();
    let (w, h) = (view.width, view.height);

    // In full screen with the mouse locked the page has the window, and
    // only the line at the top stands, drawn over the page after it
    // (SPEC-11.3.9). It is drawn here too, so that the shell's list says
    // what it says.
    if let Some(host) = view.bare {
        // The marks whole, and the host in the room they leave, by its end
        // as everywhere the shell names a site (SPEC-11.3.8).
        let style = styles.small;
        let marks = format!(" · {}", bare_marks(view.sound, view.restricted));
        let marks_w = text.measure(style, 0.0, &marks).map_or(0.0, |m| m.w);
        let room = (w - 40.0 - 14.0 - marks_w).max(40.0);
        let line = host_shown(text, style, host, room) + &marks;
        let lw = text.measure(style, 0.0, &line).unwrap_or_default().w + 14.0;
        let at = ((w - lw) / 2.0, 6.0, 22.0);
        let r = pill(&mut dl, text, style, (RULE, false), at, &line);
        layout.locked = Some(r);
        layout.bare = Some((r, line));
        layout.page = Rect::new(0.0, 0.0, w.max(1.0), h.max(0.0));
        dl.end().expect("balanced list");
        return (dl.bytes().to_vec(), layout);
    }

    // Tab strip: stone over a hairline.
    let _ = dl.rect(0.0, 0.0, w, TAB_STRIP_H, 0.0, STONE);
    let _ = dl.rect(0.0, TAB_STRIP_H - 1.0, w, 1.0, 0.0, RULE);
    let mut x = 8.0;
    // Room at the right for "+" and the button of full screen, and a gap
    // after each tab (granskning 0073:4).
    let n = view.tabs.len().max(1) as f32;
    let tab_w = TAB_W.min(((w - 8.0 - 32.0 - 40.0 - 6.0 * n) / n).max(40.0));
    for (i, tab) in view.tabs.iter().enumerate() {
        let r = Rect::new(x, 6.0, tab_w, TAB_STRIP_H - 6.0);
        let active = i == view.active;
        // The selected tab is paper in hairlines, open to the row under
        // it, as a folder; between two others stands a hairline.
        if active {
            let _ = dl.rect(r.x - 1.0, r.y, r.w + 2.0, r.h, 0.0, RULE);
            let _ = dl.rect(r.x, r.y + 1.0, r.w, r.h, 0.0, PAPER);
        } else if i + 1 < view.tabs.len() && i + 1 != view.active {
            let _ = dl.rect(r.right() + 3.0, r.y + 7.0, 1.0, r.h - 14.0, 0.0, RULE);
        }
        let close = Rect::new(r.right() - 24.0, r.y + 5.0, 18.0, 18.0);
        let label = if tab.loading && tab.title.is_empty() {
            "Laddar…".to_string()
        } else if tab.title.is_empty() {
            "Ny flik".to_string()
        } else {
            tab.title.clone()
        };
        let label = fit(text, styles.tab_on, &label, r.w - 38.0);
        let style = if active { styles.tab_on } else { styles.tab };
        let at = Rect::new(r.x + 12.0, r.y + 1.0, r.w - 38.0, r.h);
        centred_text(&mut dl, text, style, at, &label);
        centred_both(&mut dl, text, styles.small_muted, close, "×");
        layout.tabs.push((tab.id, r, close));
        x += tab_w + 6.0;
    }
    layout.new_tab = Rect::new(x, 8.0, 26.0, 24.0);
    centred_both(&mut dl, text, styles.glyph, layout.new_tab, "+");
    // Full screen and back (SPEC-11.3.9): four corners, out to go to it
    // and in to leave it.
    let r = Rect::new(w - 34.0, 8.0, 26.0, 24.0);
    layout.fullscreen = r;
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0 - 1.0);
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        // The corner's point, and the way its two arms go from it.
        let (px, py, ax, ay) = if view.fullscreen {
            (cx + sx * 2.0, cy + sy * 2.0, sx, sy)
        } else {
            (cx + sx * 7.0, cy + sy * 6.0, -sx, -sy)
        };
        let _ = dl.rect(px.min(px + ax * 5.0), py - 0.75, 5.0, 1.5, 0.0, INK);
        let _ = dl.rect(px - 0.75, py.min(py + ay * 4.0), 1.5, 4.0, 0.0, INK);
    }

    // Address row.
    let row_y = TAB_STRIP_H;
    let _ = dl.rect(0.0, row_y, w, ADDRESS_H, 0.0, PAPER);
    // The edge between the rows and the page.
    let _ = dl.rect(0.0, row_y + ADDRESS_H - 1.0, w, 1.0, 0.0, RULE);
    // Back and forward are chevrons, in ink when they can be pressed.
    let arrow = |dl: &mut DisplayList, x: f32, dir: f32, on: bool| {
        use vy_dl::PathCmd::{LineTo, MoveTo};
        let r = Rect::new(x, row_y + 8.0, 30.0, 28.0);
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let (a, b) = (cx + 3.0 * dir, cx - 3.0 * dir);
        let at = [MoveTo(a, cy - 6.0), LineTo(b, cy), LineTo(a, cy + 6.0)];
        let _ = dl.path(if on { INK } else { DIM }, 1.6, &at);
        r
    };
    layout.back = arrow(&mut dl, 8.0, 1.0, view.can_back);
    layout.forward = arrow(&mut dl, 42.0, -1.0, view.can_forward);
    layout.reload = Rect::new(76.0, row_y + 8.0, 30.0, 28.0);
    centred_both(&mut dl, text, styles.glyph, layout.reload, "↻");

    // What the markers that always stand in the field take of it; the
    // account button and the capability badges give way to them and to
    // the address (review 0070:5).
    let pill_w = |text: &mut TextEngine, style: u16, label: &str| {
        text.measure(style, 0.0, label).unwrap_or_default().w + 14.0 + 4.0
    };
    let mut fixed = 0.0;
    if view.close_again {
        fixed += pill_w(text, styles.on, CLOSE_AGAIN);
    }
    let withheld = view.withheld.map(|[long_label, short_label]| {
        let long = pill_w(text, styles.on, long_label);
        let label = if w - 122.0 - fixed - long >= MIN_ADDRESS_ROOM {
            long_label
        } else {
            short_label
        };
        fixed += pill_w(text, styles.on, label);
        label
    });
    if view.locked {
        fixed += pill_w(text, styles.on, LOCKED);
    }
    // Whole while the address keeps its room beside it.
    let sealed_box = view.sealed_box.then(|| {
        let long = pill_w(text, styles.on, SEALED_BOX);
        let label = if w - 122.0 - fixed - long >= MIN_ADDRESS_ROOM {
            SEALED_BOX
        } else {
            SEALED_BOX_SHORT
        };
        fixed += pill_w(text, styles.on, label);
        label
    });
    let listening = view.listening.map(|l| {
        let long = pill_w(text, styles.on, listens(l));
        let room = w - 122.0 - fixed - long >= MIN_ADDRESS_ROOM;
        let short = listens(l).split(" · ").next().filter(|_| !room);
        let label = short.unwrap_or(listens(l));
        fixed += pill_w(text, styles.on, label);
        label
    });
    // How they listen stands instead of it where both have no room.
    let sound = view.sound.map(|s| sound_label(s, view.volume));
    let sound = sound.filter(|label| {
        let wide = fixed + pill_w(text, styles.on, label);
        let both = view.listening.is_none() || w - 122.0 - wide >= MIN_ADDRESS_ROOM;
        fixed = if both { wide } else { fixed };
        both
    });
    if view.zoom != 1.0 {
        let zoom = format!("{} %", (view.zoom * 100.0).round() as i32);
        fixed += pill_w(text, styles.small_muted, &zoom);
    }
    if let Some(sandbox) = view.sandbox {
        fixed += pill_w(text, styles.small_restricted, sandbox);
    }
    if view.inaccessible {
        fixed += pill_w(text, styles.small_muted, "otillgänglig");
    }
    if view.needs_gpu {
        fixed += pill_w(text, styles.small_restricted, NEEDS_GPU);
    }
    if view.too_slow {
        fixed += pill_w(text, styles.small_restricted, TOO_SLOW);
    }
    // The account button stands right of the address field, outside it:
    // a marker in the field says something of the page, and this is the
    // client's own.
    let account_w = view.account.map_or(0.0, |label| {
        let wide = text.measure(styles.small, 0.0, label).unwrap_or_default().w + 20.0;
        // Never so wide that the address has no room.
        let most = (w - 128.0 - MIN_ADDRESS_ROOM - fixed).max(56.0);
        wide.min(most).min((w - 162.0).max(0.0))
    });
    let account_gap = if account_w > 0.0 { 6.0 } else { 0.0 };
    let field = Rect::new(
        114.0,
        row_y + 7.0,
        (w - 122.0 - account_w - account_gap).max(40.0),
        30.0,
    );
    layout.address = field;
    if let Some(label) = view.account.filter(|_| account_w >= 40.0) {
        let r = Rect::new(field.right() + account_gap, field.y, account_w, field.h);
        // With no room for its words it says what it is.
        let cut = fit(text, styles.small, label, r.w - 12.0);
        let label = if r.w < 100.0 && cut != label {
            "Vy-ID".to_string()
        } else {
            cut
        };
        button(&mut dl, text, styles, r, &label, false);
        layout.account = Some(r);
    }
    // Stone, and paper in a ring of the accent while it has the keys.
    let focused = view.address.focused();
    let f = field;
    let _ = dl.rect(
        f.x,
        f.y,
        f.w,
        f.h,
        4.0,
        if focused { ACCENT } else { STONE },
    );
    if focused {
        let _ = dl.rect(f.x + 2.0, f.y + 2.0, f.w - 4.0, f.h - 4.0, 2.0, PAPER);
    }
    // Markers and badges from the right, inside the field. The restricted
    // marker carries its reason when the address keeps room enough after
    // every pill is placed; otherwise the marker stands alone.
    let restricted_label = view.restricted.then(|| {
        let alone = "begränsat läge".to_string();
        let Some(why) = view.restriction else {
            return alone;
        };
        let long = format!("{alone}: {why}");
        let mut others = fixed;
        for (name, granted) in view.badges {
            let style = if *granted {
                styles.small_white
            } else {
                styles.small_muted
            };
            others += pill_w(text, style, name);
        }
        let long_w = pill_w(text, styles.small_restricted, &long);
        let room = field.right() - 6.0 - others - long_w - 4.0 - (field.x + 10.0);
        if room >= MIN_ADDRESS_ROOM {
            long
        } else {
            alone
        }
    });
    let mut right = field.right() - 8.0;
    let mut mark =
        |dl: &mut DisplayList, text: &mut TextEngine, style: u16, edge: u32, label: &str| -> Rect {
            let pw = text.measure(style, 0.0, label).unwrap_or_default().w + 14.0;
            let at = (right - pw, field.y + 5.0, 20.0);
            let r = pill(dl, text, style, (edge, false), at, label);
            right -= pw + 4.0;
            r
        };
    // Not under a question or the panel: the shell shows neither while
    // it says this (SPEC-11.3.7).
    if view.close_again && view.ask.is_none() && view.panel.is_none() {
        mark(&mut dl, text, styles.on, ACCENT, CLOSE_AGAIN);
    }
    if let Some(label) = listening {
        mark(&mut dl, text, styles.on, ACCENT, label);
    }
    if let Some(label) = withheld {
        layout.withheld = Some((mark(&mut dl, text, styles.on, ACCENT, label), label));
    }
    if view.locked {
        layout.locked = Some(mark(&mut dl, text, styles.on, ACCENT, LOCKED));
    }
    if let Some(label) = sealed_box {
        layout.sealed_box = Some(mark(&mut dl, text, styles.on, ACCENT, label));
    }
    if let Some(label) = &sound {
        layout.sound = Some(mark(&mut dl, text, styles.on, ACCENT, label));
    }
    let quiet = styles.small_muted;
    if view.zoom != 1.0 {
        let zoom = format!("{} %", (view.zoom * 100.0).round() as i32);
        mark(&mut dl, text, quiet, RULE, &zoom);
    }
    let warn = styles.small_restricted;
    if let Some(label) = &restricted_label {
        mark(&mut dl, text, warn, RESTRICTED, label);
    }
    if let Some(label) = view.sandbox {
        mark(&mut dl, text, warn, RESTRICTED, label);
    }
    if view.inaccessible {
        mark(&mut dl, text, quiet, RULE, "otillgänglig");
    }
    if view.needs_gpu {
        mark(&mut dl, text, warn, RESTRICTED, NEEDS_GPU);
    }
    if view.too_slow {
        mark(&mut dl, text, warn, RESTRICTED, TOO_SLOW);
    }
    // The address keeps the room it needs to say whose the site is,
    // whatever a page asks for: the badges that would take it fold into
    // a count (review 0070:5).
    let text_x = field.x + 10.0;
    let keep = if view.address.focused() {
        MIN_ADDRESS_ROOM
    } else {
        let style = styles.address;
        let least = address_shown(text, style, view.address.text(), MIN_ADDRESS_ROOM);
        let wide = text.measure(style, 0.0, &least).map_or(0.0, |m| m.w);
        wide.min(MIN_ADDRESS_ROOM)
    };
    let pill_y = field.y + 5.0;
    let mut folded = 0;
    // A capability granted is filled with the accent, one that is not is
    // open; a click on either changes it.
    for (i, (name, granted)) in view.badges.iter().enumerate().rev() {
        let (style, edge) = if *granted {
            (styles.small_white, ACCENT)
        } else {
            (quiet, DIM)
        };
        let pw = text.measure(style, 0.0, name).unwrap_or_default().w + 14.0;
        // Room for the count too, while a badge is left to fold.
        let count = if i > 0 { 34.0 } else { 0.0 };
        if right - pw - 8.0 - count - text_x < keep {
            folded = i + 1;
            break;
        }
        let at = (right - pw, pill_y, 20.0);
        let r = pill(&mut dl, text, style, (edge, *granted), at, name);
        right -= pw + 4.0;
        layout.badges.push((name, r));
    }
    if folded > 0 {
        let label = format!("+{folded}");
        let pw = text.measure(quiet, 0.0, &label).unwrap_or_default().w + 14.0;
        if right - pw - 8.0 - text_x >= keep {
            pill(
                &mut dl,
                text,
                quiet,
                (RULE, false),
                (right - pw, pill_y, 20.0),
                &label,
            );
            right -= pw + 4.0;
        }
    }
    layout.badges.reverse();
    // The address text, clipped to the room left of the markers.
    layout.address_text_x = text_x;
    let room = (right - 4.0 - text_x).max(0.0);
    let _ = dl.clip_push(text_x, field.y + 1.0, room, field.h - 2.0, 0.0);
    let shown = view.address.text();
    let style = if view.address.focused() {
        styles.address
    } else if shown.is_empty() {
        styles.address_muted
    } else {
        styles.address
    };
    let line_h = 14.0 * vy_render::text::LINE_HEIGHT_FACTOR;
    let text_y = field.y + (field.h - line_h) / 2.0;
    // A field with the keys follows its caret: the end of a long
    // address can be seen there, not only its start (review 0070:3).
    let caret_x = text
        .caret(style, shown, view.address.caret())
        .map_or(0.0, |c| c.0);
    let shift = if view.address.focused() {
        (caret_x + 2.0 - room).max(0.0)
    } else {
        0.0
    };
    layout.address_shift = shift;
    let text_x = text_x - shift;
    if view.address.focused() {
        if let Some((a, b)) = view.address.selection() {
            let x0 = text.caret(style, shown, a).map_or(0.0, |c| c.0);
            let x1 = text.caret(style, shown, b).map_or(0.0, |c| c.0);
            let _ = dl.rect(text_x + x0, text_y, x1 - x0, line_h, 2.0, SELECTION);
        }
    }
    if shown.is_empty() && !view.address.focused() {
        let _ = dl.text(
            text_x,
            text_y,
            0.0,
            styles.address_muted,
            "Skriv en vy://-adress (Ctrl+L)".as_bytes(),
        );
    } else if view.address.focused() {
        let _ = dl.text(text_x, text_y, 0.0, style, shown.as_bytes());
    } else {
        let shown = address_shown(text, style, shown, room);
        let _ = dl.text(text_x, text_y, 0.0, style, shown.as_bytes());
    }
    if view.address.focused() {
        let _ = dl.rect(text_x + caret_x, text_y + 1.0, 1.0, line_h - 2.0, 0.0, INK);
    }
    let _ = dl.clip_pop();

    let y = row_y + ADDRESS_H;
    // Loading bar.
    if view.loading {
        let _ = dl.rect(0.0, y - LOADING_H, w * 0.35, LOADING_H, 0.0, ACCENT);
    }
    layout.chrome_h = y;
    let panel_w = if view.devtools {
        devtools::PANEL_W.min(w * 0.5)
    } else {
        0.0
    };
    layout.page = Rect::new(0.0, y, (w - panel_w).max(1.0), (h - y).max(0.0));
    if view.devtools {
        let r = Rect::new(w - panel_w, y, panel_w, (h - y).max(0.0));
        layout.devtools = Some(r);
        let _ = dl.rect(r.x, r.y, r.w, r.h, 0.0, PAPER);
    }
    let page = layout.page;
    // A question stands in the shell's own row, over the address row
    // from edge to edge: where no page ever draws, so that no page can
    // paint one that stands where a real one does (SPEC-G.2.5; review
    // 0069:10). Its pixels come from `draw_dialog`; here only where it
    // is and where its answers are.
    //
    // While the shell asks, there or with the account panel, the mark
    // of a page that sounds stands beside what it asks, in a place of
    // its own at the right of the row: in sight, and a click on it
    // silences the tab, whatever lies over the field it otherwise
    // stands in (SPEC-F.2.8; review 0071:9).
    let mut over_w = w;
    if let Some(silenced) = view
        .sound
        .filter(|_| view.ask.is_some() || view.panel.is_some())
    {
        let label = if silenced { "tystad" } else { "ljud" };
        let pw = text.measure(styles.on, 0.0, label).map_or(0.0, |m| m.w) + 14.0;
        over_w = (w - pw - 8.0).max(1.0);
        let top = if view.panel.is_some() { 0.0 } else { row_y };
        let _ = dl.rect(over_w, top, w - over_w, y - top - 1.0, 0.0, PAPER);
        let at = (over_w + 4.0, row_y + 12.0, 20.0);
        layout.sound = Some(pill(&mut dl, text, styles.on, (ACCENT, false), at, label));
    }
    if view.ask.is_some() {
        let dialog = Rect::new(4.0, row_y + 2.0, (over_w - 8.0).max(1.0), DIALOG_H);
        let (allow, deny) = dialog_buttons(dialog.w);
        let at = |r: Rect| Rect::new(dialog.x + r.x, dialog.y + r.y, r.w, r.h);
        layout.dialog = Some(dialog);
        layout.allow = Some(at(allow));
        layout.deny = Some(at(deny));
    }

    // The find bar lies over the top right of the page area; its pixels
    // come from `draw_find`.
    if view.find {
        let fw = FIND_W.min(page.w - 16.0).max(160.0);
        let bar = Rect::new(page.right() - fw - 8.0, page.y + 8.0, fw, FIND_H);
        let parts = find_parts(fw);
        let at = |r: Rect| Rect::new(bar.x + r.x, bar.y + r.y, r.w, r.h);
        layout.find = Some(bar);
        layout.find_field = Some(at(parts.0));
        layout.find_prev = Some(at(parts.2));
        layout.find_next = Some(at(parts.3));
        layout.find_close = Some(at(parts.4));
    }

    // The account panel lies over the tab strip and the address row,
    // from the window's corner: its parts are where `panel_parts` has
    // them, and its pixels come from `draw_panel`.
    if let Some(form) = view.panel {
        layout.panel = Some(Rect::new(0.0, 0.0, over_w, PANEL_H));
        layout.panel_parts = panel_parts(over_w, form);
    }

    // The page area, when the shell draws it.
    let _ = dl.rect(page.x, page.y, page.w, page.h, 0.0, PAPER);
    let _ = dl.clip_push(page.x, page.y, page.w, page.h, 0.0);
    let margin = 32.0_f32.min(page.w / 8.0);
    let column = (page.w - 2.0 * margin).clamp(10.0, 720.0);
    match view.page {
        PageView::Page => {}
        PageView::Empty(focus) => {
            let focus = focus.filter(|_| !view.address.focused());
            welcome(
                &mut dl,
                text,
                styles,
                page,
                view.address,
                focus,
                &mut layout,
            );
        }
        PageView::Loading { here } => {
            let r = Rect::new(page.x, page.y + page.h * 0.3, page.w, 30.0);
            let says = if here {
                "Gör sidan klar…"
            } else {
                "Hämtar sidan…"
            };
            centred_both(&mut dl, text, styles.page_muted, r, says);
        }
        PageView::Error {
            title,
            detail,
            external,
        } => {
            let mut ty = page.y + margin;
            let _ = dl.text(page.x + margin, ty, column, styles.title, title.as_bytes());
            ty += 22.0 * vy_render::text::LINE_HEIGHT_FACTOR + 12.0;
            let size = text
                .measure(styles.body, column, detail)
                .unwrap_or_default();
            let _ = dl.text(page.x + margin, ty, column, styles.body, detail.as_bytes());
            ty += size.h + 20.0;
            if let Some(url) = external {
                let label = format!("Öppna {url} i webbläsaren");
                let label = fit(text, styles.small_white, &label, column - 24.0);
                let size = text
                    .measure(styles.small_white, 0.0, &label)
                    .unwrap_or_default();
                let b = Rect::new(page.x + margin, ty, size.w + 24.0, 30.0);
                button(&mut dl, text, styles, b, &label, true);
                layout.external = Some(b);
            }
        }
        PageView::Fallback(blocks) => {
            let mut ty = page.y + margin;
            for block in blocks {
                let (style, s, indent, after) = match block {
                    Block::Heading { level: 1, text } => (styles.heading1, text.clone(), 0.0, 10.0),
                    Block::Heading { level: 2, text } => (styles.heading2, text.clone(), 0.0, 8.0),
                    Block::Heading { text, .. } => (styles.heading3, text.clone(), 0.0, 6.0),
                    Block::Paragraph(text) => (styles.body, text.clone(), 0.0, 12.0),
                    Block::Item { marker, text } => {
                        (styles.body, format!("{marker} {text}"), 16.0, 4.0)
                    }
                };
                let size = text.measure(style, column - indent, &s).unwrap_or_default();
                let _ = dl.text(
                    page.x + margin + indent,
                    ty,
                    column - indent,
                    style,
                    s.as_bytes(),
                );
                ty += size.h + after;
            }
        }
        PageView::Stopped {
            reason,
            explanation,
            can_clear,
        } => {
            let mut ty = page.y + margin;
            let _ = dl.text(
                page.x + margin,
                ty,
                column,
                styles.title,
                "Sidan stannade".as_bytes(),
            );
            ty += 22.0 * vy_render::text::LINE_HEIGHT_FACTOR + 12.0;
            // What it means, when the shell can say, then what was
            // reported; else what was reported, as the text.
            let mut paragraph = |dl: &mut DisplayList, style: u16, s: &str, after: f32| {
                let _ = dl.text(page.x + margin, ty, column, style, s.as_bytes());
                ty += text.measure(style, column, s).unwrap_or_default().h + after;
            };
            match explanation {
                Some(plain) => {
                    paragraph(&mut dl, styles.body, plain, 8.0);
                    paragraph(&mut dl, styles.page_muted, reason, 16.0);
                }
                None => paragraph(&mut dl, styles.body, reason, 16.0),
            }
            // The ways out: load it again, or first clear what it saved.
            let mut bx = page.x + margin;
            let mut way = |dl: &mut DisplayList, label: &str, primary: bool| {
                let style = if primary {
                    styles.small_white
                } else {
                    styles.small
                };
                let size = text.measure(style, 0.0, label).unwrap_or_default();
                let b = Rect::new(bx, ty, size.w + 24.0, 30.0);
                button(dl, text, styles, b, label, primary);
                bx = b.right() + 10.0;
                b
            };
            layout.reload_page = Some(way(&mut dl, "Ladda om", true));
            if can_clear {
                layout.clear_storage = Some(way(&mut dl, "Rensa sidans lagring", false));
            }
            ty += 30.0 + 14.0;
            let _ = dl.text(
                page.x + margin,
                ty,
                column,
                styles.page_muted,
                "Andra flikar påverkas inte.".as_bytes(),
            );
        }
    }
    let _ = dl.clip_pop();
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), layout)
}

/// The find bar's field, label, previous, next and close, in the bar's
/// own coordinates for a bar `w` wide.
fn find_parts(w: f32) -> (Rect, Rect, Rect, Rect, Rect) {
    let close = Rect::new(w - 32.0, 6.0, 24.0, 24.0);
    let next = Rect::new(w - 60.0, 6.0, 24.0, 24.0);
    let prev = Rect::new(w - 88.0, 6.0, 24.0, 24.0);
    let label = Rect::new(prev.x - 92.0, 6.0, 88.0, 24.0);
    let field = Rect::new(8.0, 5.0, (label.x - 12.0).max(20.0), 26.0);
    (field, label, prev, next, close)
}

/// The find bar (Ctrl+F) `width` wide: its own display list, `(bytes,
/// width, height)` in logical pixels, composited over the page area after
/// the page and its highlights. Opaque, so a page cannot draw a fake one.
pub fn draw_find(
    text: &mut TextEngine,
    styles: &Styles,
    field: &AddressField,
    label: &str,
    width: f32,
) -> (Vec<u8>, f32, f32) {
    let (w, h) = (width.max(1.0), FIND_H);
    let (f, l, prev, next, close) = find_parts(w);
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    let _ = dl.rect(0.0, 0.0, w, h, 3.0, DIM);
    let _ = dl.rect(1.0, 1.0, w - 2.0, h - 2.0, 2.0, PAPER);
    let _ = dl.rect(f.x, f.y, f.w, f.h, 3.0, DIM);
    let _ = dl.rect(f.x + 1.0, f.y + 1.0, f.w - 2.0, f.h - 2.0, 2.0, PAPER);
    let tx = f.x + 6.0;
    let line_h = 13.0 * vy_render::text::LINE_HEIGHT_FACTOR;
    let ty = f.y + (f.h - line_h) / 2.0;
    let shown = field.text();
    let _ = dl.clip_push(tx, f.y + 1.0, f.w - 10.0, f.h - 2.0, 0.0);
    if field.focused() {
        if let Some((a, b)) = field.selection() {
            let x0 = text.caret(styles.ui, shown, a).map_or(0.0, |c| c.0);
            let x1 = text.caret(styles.ui, shown, b).map_or(0.0, |c| c.0);
            let _ = dl.rect(tx + x0, ty, x1 - x0, line_h, 2.0, SELECTION);
        }
    }
    if shown.is_empty() {
        let _ = dl.text(tx, ty, 0.0, styles.small_muted, "Sök på sidan".as_bytes());
    } else {
        let _ = dl.text(tx, ty, 0.0, styles.ui, shown.as_bytes());
    }
    if field.focused() {
        let cx = text
            .caret(styles.ui, shown, field.caret())
            .map_or(0.0, |c| c.0);
        let _ = dl.rect(tx + cx, ty + 1.0, 1.0, line_h - 2.0, 0.0, INK);
    }
    let _ = dl.clip_pop();
    let label = fit(text, styles.small_muted, label, l.w);
    centred_text(&mut dl, text, styles.small_muted, l, &label);
    for (r, glyph) in [(prev, "‹"), (next, "›"), (close, "×")] {
        let _ = dl.rect(r.x, r.y, r.w, r.h, 3.0, STONE);
        centred_both(&mut dl, text, styles.ui_bold, r, glyph);
    }
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), w, h)
}

/// The devtools panel (F12, SPEC-11.4.1) `w` × `h`: the pane tabs on top,
/// then `lines` from `scroll` on, as many as fit. Its own display list,
/// `(bytes, hits)` with the hit rectangles in the panel's coordinates;
/// composited into the panel's place beside the page area.
pub fn draw_devtools(
    text: &mut TextEngine,
    styles: &Styles,
    pane: Pane,
    lines: &[Line],
    scroll: usize,
    size: (f32, f32),
) -> (Vec<u8>, Vec<(Rect, DevHit)>) {
    let (w, h) = (size.0.max(1.0), size.1.max(1.0));
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    let mut hits = Vec::new();
    let _ = dl.rect(0.0, 0.0, w, h, 0.0, PAPER);
    let _ = dl.rect(0.0, 0.0, 1.0, h, 0.0, RULE);
    let _ = dl.rect(1.0, 0.0, w - 1.0, devtools::HEADER_H, 0.0, STONE);
    let _ = dl.rect(1.0, devtools::HEADER_H - 1.0, w - 1.0, 1.0, 0.0, RULE);
    let mut x = 6.0;
    for p in Pane::ALL {
        let style = if p == pane {
            styles.ui_bold
        } else {
            styles.small
        };
        let size = text.measure(style, 0.0, p.label()).unwrap_or_default();
        let r = Rect::new(x, 4.0, size.w + 14.0, devtools::HEADER_H - 8.0);
        if p == pane {
            let _ = dl.rect(r.x, r.y, r.w, r.h, 4.0, PAPER);
        }
        centred_both(&mut dl, text, style, r, p.label());
        hits.push((r, DevHit::Pane(p)));
        x += r.w + 2.0;
    }
    let top = devtools::HEADER_H + 4.0;
    let fit_n = ((h - top) / devtools::LINE_H).floor().max(0.0) as usize;
    let _ = dl.clip_push(1.0, top, w - 2.0, h - top, 0.0);
    for (k, (i, line)) in lines
        .iter()
        .enumerate()
        .skip(scroll)
        .take(fit_n)
        .enumerate()
    {
        let r = Rect::new(
            1.0,
            top + k as f32 * devtools::LINE_H,
            w - 2.0,
            devtools::LINE_H,
        );
        let style = if line.command.is_some() {
            styles.mono_button
        } else if line.strong {
            styles.mono_strong
        } else {
            styles.mono
        };
        if line.strong && line.command.is_some() {
            let _ = dl.rect(r.x, r.y, r.w, r.h, 0.0, SELECTION);
        }
        let _ = dl.text(r.x + 7.0, r.y + 1.0, 0.0, style, line.text.as_bytes());
        hits.push((r, DevHit::Line(i)));
    }
    let _ = dl.clip_pop();
    if lines.len() > scroll + fit_n {
        let more = format!("↓ {} rader till", lines.len() - scroll - fit_n);
        let size = text
            .measure(styles.small_muted, 0.0, &more)
            .unwrap_or_default();
        let _ = dl.rect(w - size.w - 16.0, h - 20.0, size.w + 12.0, 18.0, 4.0, STONE);
        let _ = dl.text(
            w - size.w - 10.0,
            h - 19.0,
            0.0,
            styles.small_muted,
            more.as_bytes(),
        );
    }
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), hits)
}

/// The two answers within a question `w` wide, in its own coordinates.
fn dialog_buttons(w: f32) -> (Rect, Rect) {
    (
        Rect::new(w - 168.0, 7.0, 72.0, 26.0),
        Rect::new(w - 88.0, 7.0, 72.0, 26.0),
    )
}

/// The question `ask`, for the shell's own row: its own display list,
/// `(bytes, width, height)` in logical pixels, composited over the
/// address row (see `compose`). As wide as the row, and opaque. Two
/// lines, and the two answers at their right.
pub fn draw_dialog(
    text: &mut TextEngine,
    styles: &Styles,
    ask: &Ask<'_>,
    width: f32,
) -> (Vec<u8>, f32, f32) {
    let (w, h) = (width.max(1.0), DIALOG_H);
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    let (yes, no) = ask.answers();
    let room = (w - 200.0).max(20.0);
    // The longest of `wordings` that has room, else the last cut to it.
    let pick = |text: &mut TextEngine, style: u16, wordings: &[String]| {
        wordings
            .iter()
            .find(|q| text.measure(style, 0.0, q).map_or(0.0, |m| m.w) <= room)
            .cloned()
            .unwrap_or_else(|| fit(text, style, wordings.last().expect("a wording"), room))
    };
    // A field of the question's colour, what is asked and of whom, and
    // under it what an answer means.
    let _ = dl.rect(0.0, 0.0, w, h, 3.0, DIALOG_EDGE);
    let _ = dl.rect(1.0, 1.0, w - 2.0, h - 2.0, 2.0, DIALOG_BG);
    let (who, what) = ask.row_lines();
    let who = pick(text, styles.ui_bold, &who);
    let what = pick(text, styles.small, &what);
    let _ = dl.text(12.0, 3.0, 0.0, styles.ui_bold, who.as_bytes());
    let _ = dl.text(12.0, 21.0, 0.0, styles.small, what.as_bytes());
    let (allow, deny) = dialog_buttons(w);
    button(&mut dl, text, styles, allow, yes, true);
    button(&mut dl, text, styles, deny, no, false);
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), w, h)
}

/// The status line shown over the page's bottom-left corner while the
/// pointer is on a link: its own small display list, `(bytes, width,
/// height)` in logical pixels.
pub fn draw_status(
    text: &mut TextEngine,
    styles: &Styles,
    url: &str,
    max_w: f32,
) -> (Vec<u8>, f32, f32) {
    let label = fit(text, styles.small, url, (max_w - 20.0).max(20.0));
    let size = text.measure(styles.small, 0.0, &label).unwrap_or_default();
    let (w, h) = (size.w + 16.0, 22.0);
    let mut dl = DisplayList::new();
    dl.begin().expect("fresh list");
    let _ = dl.rect(0.0, 0.0, w, h, 0.0, DIM);
    let _ = dl.rect(1.0, 1.0, w - 2.0, h - 2.0, 0.0, PAPER);
    let _ = dl.text(8.0, (h - size.h) / 2.0, 0.0, styles.small, label.as_bytes());
    dl.end().expect("balanced list");
    (dl.bytes().to_vec(), w, h)
}

/// A shortcut of an empty tab: a plain `vy://` address on the public
/// site, opened as if the user had typed it, and nothing more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// What the tile says.
    pub name: &'static str,
    /// The line under it.
    pub line: &'static str,
    /// The address it opens.
    pub address: &'static str,
}

/// The shortcuts of an empty tab. Racet is a game in Arena's menu: the
/// page is not told where it was opened from, so its tile opens Arena.
pub const SHORTCUTS: [Shortcut; 4] = [
    Shortcut {
        name: "Arena",
        line: "Lag mot lag",
        address: "vy://www.vyber.se/arena",
    },
    Shortcut {
        name: "Racet",
        line: "i Arenas meny",
        address: "vy://www.vyber.se/arena",
    },
    Shortcut {
        name: "Brev",
        line: "Förseglade brev",
        address: "vy://www.vyber.se/brev",
    },
    Shortcut {
        name: "Hopp",
        line: "Öar i himlen",
        address: "vy://www.vyber.se/hopp",
    },
];

/// The size of the name in an empty tab.
const HERO: f32 = 56.0;
const TILE_W: f32 = 140.0;
const TILE_H: f32 = 58.0;
const GUTTER: f32 = 16.0;
const WELCOME_FIELD_H: f32 = 48.0;
/// The keys an empty tab names, and what each does.
const KEYS: [(&str, &str); 4] = [
    ("Ctrl+L", "adressen"),
    ("Tab", "genvägarna"),
    ("Ctrl+T", "ny flik"),
    ("F11", "helskärm"),
];

/// The welcome of an empty tab in `page`, on paper and set on a column:
/// the name in heavy type, what VyberWeb is, a field that gives the
/// address field the keys (and shows what is typed there), [`SHORTCUTS`]
/// as an index with the one `focus` has framed, and the keys. A low
/// window leaves out the line and the keys, so that every shortcut stays
/// in sight (granskning 0118, fynd 3). Laid out in `layout` for the
/// pointer.
fn welcome(
    dl: &mut DisplayList,
    text: &mut TextEngine,
    styles: &Styles,
    page: Rect,
    address: &AddressField,
    focus: Option<usize>,
    layout: &mut Layout,
) {
    let width = |text: &mut TextEngine, style: u16, s: &str| {
        text.measure(style, 0.0, s).map_or(0.0, |m| m.w)
    };
    let lh = vy_render::text::LINE_HEIGHT_FACTOR;
    let _ = dl.rect(page.x, page.y, page.w, page.h, 0.0, PAPER);
    let col = (page.w - 2.0 * 24.0_f32.min(page.w / 10.0)).clamp(40.0, 680.0);
    let x0 = (page.x + (page.w - col) / 2.0).round();
    let n = SHORTCUTS.len();
    // Four in a row, or two and two (three and one would be lopsided).
    let cols = if col >= 4.0 * TILE_W + 3.0 * GUTTER {
        n
    } else {
        2
    };
    let rows = n.div_ceil(cols) as f32;
    let hero_h = HERO * lh;
    let tiles = rows * (TILE_H + GUTTER) - GUTTER;
    let full = hero_h + 6.0 + 17.0 * lh + 80.0 + WELCOME_FIELD_H + tiles + 51.0;
    let low = page.h < full + 48.0;
    let (gap, field_h, row_gap) = if low {
        (14.0, 40.0, 10.0)
    } else {
        (40.0, WELCOME_FIELD_H, GUTTER)
    };
    let tiles_h = rows * (TILE_H + row_gap) - row_gap;
    let block = if low {
        hero_h + 2.0 * gap + field_h + tiles_h
    } else {
        full
    };
    let mut y = (page.y + ((page.h - block) * 0.4).max(8.0)).round();

    // The name, set tight: each letter where it ends in the name, drawn
    // a little closer for each letter before it.
    let name = "VyberWeb";
    for (i, (at, c)) in name.char_indices().enumerate() {
        let letter = &name[at..at + c.len_utf8()];
        let end = width(text, styles.hero, &name[..at + letter.len()]);
        let x = x0 + end - width(text, styles.hero, letter) - 2.5 * i as f32;
        let _ = dl.text(x, y, 0.0, styles.hero, letter.as_bytes());
    }
    y += hero_h;
    if !low {
        let lead = "Webben utan HTML, CSS och JavaScript.";
        let lead = fit(text, styles.lead, lead, col);
        let _ = dl.text(x0, y + 6.0, 0.0, styles.lead, lead.as_bytes());
        y += 6.0 + 17.0 * lh;
    }
    y += gap;

    // The field: the address field's keys, shown big, on a line of ink
    // that turns to the accent while it has them.
    let f = Rect::new(x0, y, col, field_h);
    layout.welcome_field = Some(f);
    let typing = address.focused();
    let line = if typing { ACCENT } else { INK };
    let _ = dl.rect(f.x, f.bottom() - 2.0, f.w, 2.0, 0.0, line);
    let ty = f.y + (f.h - 20.0 * lh) / 2.0;
    let hint_w = width(text, styles.small_muted, "Ctrl+L");
    let hint = (f.right() - hint_w, ty + 7.0);
    let _ = dl.text(hint.0, hint.1, 0.0, styles.small_muted, b"Ctrl+L");
    let room = (f.w - hint_w - 16.0).max(0.0);
    let _ = dl.clip_push(f.x, f.y, room, f.h, 0.0);
    match address.text() {
        typed if typing && !typed.is_empty() => {
            // Its end, when it is longer than the field.
            let shift = (width(text, styles.field, typed) - room).max(0.0);
            let _ = dl.text(f.x - shift, ty, 0.0, styles.field, typed.as_bytes());
        }
        _ => {
            let hint = if typing {
                "Skriv adressen och tryck Enter"
            } else {
                "Skriv en vy://-adress"
            };
            let _ = dl.text(f.x, ty, 0.0, styles.field_hint, hint.as_bytes());
        }
    }
    let _ = dl.clip_pop();
    y += field_h + gap;

    // The shortcuts as an index: a line over each, its name and what it
    // is; the one with the keyboard framed in the accent.
    let tile_w = ((col - (cols as f32 - 1.0) * GUTTER) / cols as f32).floor();
    for (i, s) in SHORTCUTS.iter().enumerate() {
        let (c, r) = ((i % cols) as f32, (i / cols) as f32);
        let t = Rect::new(
            x0 + c * (tile_w + GUTTER),
            y + r * (TILE_H + row_gap),
            tile_w,
            TILE_H,
        );
        if focus == Some(i) {
            let _ = dl.rect(t.x - 6.0, t.y - 4.0, t.w + 12.0, t.h + 8.0, 3.0, ACCENT);
            let _ = dl.rect(t.x - 4.0, t.y - 2.0, t.w + 8.0, t.h + 4.0, 1.0, PAPER);
        }
        let _ = dl.rect(t.x, t.y, t.w, 1.0, 0.0, INK);
        let _ = dl.text(t.x, t.y + 12.0, 0.0, styles.tile, s.name.as_bytes());
        let ly = t.y + 14.0 + 17.0 * lh;
        let _ = dl.text(t.x, ly, 0.0, styles.page_muted, s.line.as_bytes());
        layout.shortcuts.push(t);
    }
    if !low {
        let (mut x, ky) = (x0, y + tiles_h + 36.0);
        for (key, what) in KEYS {
            let (kw, ww) = (
                width(text, styles.key, key),
                width(text, styles.small_muted, what),
            );
            if x + kw + 5.0 + ww > x0 + col {
                break;
            }
            let _ = dl.text(x, ky, 0.0, styles.key, key.as_bytes());
            let _ = dl.text(x + kw + 5.0, ky, 0.0, styles.small_muted, what.as_bytes());
            x += kw + 5.0 + ww + 24.0;
        }
    }
}

/// What a capability is called when the user is asked (SPEC-8.2.3).
pub fn cap_label(name: &str) -> &'static str {
    match name {
        "net" => "nätverket",
        "storage" => "lagring",
        "clipboard" => "urklippet",
        "hires_time" => "en finare klocka",
        "ime" => "textinmatning",
        "persist_frame" => "ritning i bakgrunden",
        _ => "en okänd capability",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view<'a>(tabs: &'a [TabInfo], address: &'a AddressField) -> View<'a> {
        View {
            width: 800.0,
            height: 600.0,
            tabs,
            active: 0,
            address,
            can_back: false,
            can_forward: false,
            restricted: false,
            restriction: None,
            sandbox: None,
            inaccessible: false,
            needs_gpu: false,
            too_slow: false,
            locked: false,
            sealed_box: false,
            withheld: None,
            close_again: false,
            sound: None,
            listening: None,
            volume: 100,
            loading: false,
            badges: &[],
            ask: None,
            page: PageView::Page,
            zoom: 1.0,
            find: false,
            devtools: false,
            account: None,
            panel: None,
            fullscreen: false,
            bare: None,
        }
    }

    /// SPEC-9.6.1, SPEC-8.2.3: the chrome is a display list of the shell's
    /// own with the address text in it; its layout gives the page area
    /// below the chrome and places every button; the same view draws the
    /// same bytes. A capability question lies over the address row as
    /// its own list and moves neither the chrome nor the page.
    #[test]
    fn spec_9_6_1_chrome_layout_is_deterministic() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let tabs = vec![
            TabInfo {
                id: 1,
                title: "Hej från Vy".into(),
                loading: false,
            },
            TabInfo {
                id: 2,
                title: String::new(),
                loading: true,
            },
        ];
        let mut address = AddressField::new();
        address.set_committed("vy://docs.example/rapport");
        let v = view(&tabs, &address);
        let (bytes, layout) = draw(&v, &mut text, &styles);
        let (again, layout2) = draw(&v, &mut text, &styles);
        assert_eq!(bytes, again);
        assert_eq!(layout, layout2);
        assert_eq!(layout.chrome_h, TAB_STRIP_H + ADDRESS_H);
        assert_eq!(layout.page, Rect::new(0.0, 78.0, 800.0, 522.0));
        assert_eq!(layout.tabs.len(), 2);
        assert!(layout.tabs[0].1.contains(20.0, 20.0));
        assert!(layout.tabs[0]
            .2
            .contains(layout.tabs[0].1.right() - 15.0, 20.0));
        assert!(layout.new_tab.x > layout.tabs[1].1.right());
        assert!(layout.address.contains(300.0, 56.0));
        assert!(!layout.address.contains(300.0, 80.0));
        let ops = vy_dl::decode(&bytes).unwrap();
        let texts: Vec<String> = ops
            .iter()
            .filter_map(|op| match op {
                vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"vy://docs.example/rapport".to_string()));
        assert!(texts.contains(&"Hej från Vy".to_string()));
        assert!(texts.contains(&"Laddar…".to_string()));
        assert!(layout.allow.is_none() && layout.dialog.is_none());

        let mut asking = view(&tabs, &address);
        asking.ask = Some(Ask::Capability("docs.example", "clipboard"));
        asking.badges = &[("net", true), ("clipboard", false)];
        asking.restricted = true;
        asking.inaccessible = true;
        asking.zoom = 1.25;
        let (asking_bytes, layout) = draw(&asking, &mut text, &styles);
        // The question moves nothing: the chrome's height and the page
        // area are those of the view without it. The question lies over
        // the address row, where no page draws, its buttons inside it.
        assert_eq!(layout.chrome_h, TAB_STRIP_H + ADDRESS_H);
        assert_eq!(layout.page, Rect::new(0.0, 78.0, 800.0, 522.0));
        let dialog = layout.dialog.unwrap();
        assert_eq!(dialog, Rect::new(4.0, 36.0, 792.0, DIALOG_H));
        assert!(dialog.bottom() <= layout.page.y);
        let allow = layout.allow.unwrap();
        assert!(allow.contains(796.0 - 168.0 + 10.0, 36.0 + 20.0));
        assert!(layout.deny.unwrap().x > allow.right());
        for r in [allow, layout.deny.unwrap()] {
            assert!(r.y >= dialog.y && r.bottom() <= dialog.bottom());
            assert!(r.x >= dialog.x && r.right() <= dialog.right());
        }
        assert_eq!(layout.badges.len(), 2);
        assert_eq!(layout.badges[0].0, "net");
        assert!(
            layout.badges[0].1.x < layout.badges[1].1.x,
            "in request order"
        );
        let decode = |bytes: &[u8]| -> Vec<String> {
            vy_dl::decode(bytes)
                .unwrap()
                .iter()
                .filter_map(|op| match op {
                    vy_dl::Op::Text { text, .. } => {
                        Some(String::from_utf8_lossy(text).into_owned())
                    }
                    _ => None,
                })
                .collect()
        };
        let texts = decode(&asking_bytes);
        for expected in [
            "begränsat läge",
            "otillgänglig",
            "net",
            "clipboard",
            "125 %",
        ] {
            assert!(
                texts.contains(&expected.to_string()),
                "{expected}: {texts:?}"
            );
        }
        assert!(
            !texts
                .iter()
                .any(|t| t == "Tillåt" || t.contains("urklippet")),
            "the question is not part of the chrome's list: {texts:?}"
        );
        let ask = Ask::Capability("docs.example", "clipboard");
        let (dialog_bytes, dw, dh) = draw_dialog(&mut text, &styles, &ask, dialog.w);
        assert_eq!((dw, dh), (792.0, DIALOG_H));
        let texts = decode(&dialog_bytes);
        assert_eq!(texts[0], "docs.example vill använda urklippet (clipboard).");
        assert!(texts.contains(&"Tillåt".to_string()));
        assert!(texts.contains(&"Neka".to_string()));
        // The question about the page's storage: the same surface and
        // places, its own words.
        let clear = Ask::ClearStorage("vy://docs.example");
        let mut clearing = view(&tabs, &address);
        clearing.ask = Some(clear);
        let (_, clearing_layout) = draw(&clearing, &mut text, &styles);
        assert_eq!(clearing_layout.dialog, layout.dialog);
        assert_eq!(clearing_layout.allow, layout.allow);
        assert_eq!(clearing_layout.deny, layout.deny);
        let (bytes, _, _) = draw_dialog(&mut text, &styles, &clear, dialog.w);
        let asked = decode(&bytes);
        assert_eq!(
            asked[..2],
            [
                "Rensa allt som vy://docs.example har sparat?",
                "Det går inte att ångra."
            ]
        );
        assert!(asked.contains(&"Rensa".to_string()) && asked.contains(&"Avbryt".to_string()));
        assert!(!asked.contains(&"Tillåt".to_string()));
        assert!(texts.iter().any(|t| t.contains("urklippet")));
        assert_eq!(
            draw_dialog(&mut text, &styles, &ask, dialog.w).0,
            dialog_bytes,
            "deterministic"
        );
        // SPEC-7.4.7: the question about a publisher DNS does not confirm
        // names the host and says that it is not confirmed in its first
        // line, at every width down to the narrowest window, each line a
        // whole wording (`row_shown`).
        let host = "vy-production-d83b.up.railway.app";
        let ask = Ask::Unconfirmed(host);
        let (who, what) = ask.row_lines();
        assert_eq!(ask.question(), format!("{} {}", who[0], what[0]));
        assert!(who[0].contains(host) && what[0].contains("sin server"));
        for line in &who {
            assert!(line.contains("ekräftad"), "{line}");
        }
        for width in [1280.0, 800.0, MIN_WINDOW_W] {
            let shown = row_shown(&mut text, &styles, &ask, width);
            assert!(shown[0].contains(".railway.app"), "{width}: {shown:?}");
            assert_eq!(shown[2..], ["Tillåt", "Neka"]);
        }
        // A page that is a file has no host: it is "Sidan".
        let file = Ask::Capability("", "persist_frame");
        assert!(file.question().starts_with("Sidan vill använda"));
        let (narrow_dialog, _, _) = draw_dialog(&mut text, &styles, &file, 150.0);
        assert!(!narrow_dialog.is_empty());

        // Error and fallback views draw their content in the page area.
        let mut err = view(&tabs, &address);
        err.page = PageView::Error {
            title: "Inte en Vy-sida",
            detail: "text/html",
            external: Some("https://docs.example/"),
        };
        let (bytes, layout) = draw(&err, &mut text, &styles);
        let ext = layout.external.unwrap();
        assert!(ext.y > layout.chrome_h);
        assert!(String::from_utf8_lossy(&bytes).contains("Inte en Vy-sida"));
        let blocks = crate::markdown::parse("# Reserv\n\nEn text.");
        let mut fb = view(&tabs, &address);
        fb.page = PageView::Fallback(&blocks);
        let (bytes, _) = draw(&fb, &mut text, &styles);
        assert!(String::from_utf8_lossy(&bytes).contains("Reserv"));
        let (status, w, h) = draw_status(&mut text, &styles, "vy://shop.example/produkt/1", 400.0);
        assert!(w > 50.0 && h == 22.0);
        assert!(String::from_utf8_lossy(&status).contains("vy://shop.example/produkt/1"));
        // A narrow window still lays out without overlap or panics.
        let mut narrow = view(&tabs, &address);
        narrow.width = 200.0;
        narrow.height = 100.0;
        let (_, layout) = draw(&narrow, &mut text, &styles);
        assert!(layout.page.h > 0.0);
        assert!(layout.address.w >= 40.0);
    }
    /// SPEC-7.4.3: the restricted marker carries its reason while the
    /// address keeps [`MIN_ADDRESS_ROOM`], and stands alone in a window too
    /// narrow for both; without a reason it is the marker alone.
    #[test]
    fn spec_7_4_3_restriction_reason_beside_the_marker() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let tabs = vec![TabInfo {
            id: 1,
            title: "Sida".into(),
            loading: false,
        }];
        let mut address = AddressField::new();
        address.set_committed("vy://exempel.se/");
        let texts = |v: &View<'_>, text: &mut TextEngine| -> Vec<String> {
            vy_dl::decode(&draw(v, text, &styles).0)
                .unwrap()
                .iter()
                .filter_map(|op| match op {
                    vy_dl::Op::Text { text, .. } => {
                        Some(String::from_utf8_lossy(text).into_owned())
                    }
                    _ => None,
                })
                .collect()
        };
        let mut v = view(&tabs, &address);
        v.restricted = true;
        v.restriction = Some("nyckeln saknas i DNS");
        let wide = texts(&v, &mut text);
        assert!(wide.contains(&"begränsat läge: nyckeln saknas i DNS".to_string()));
        assert!(wide.contains(&"vy://exempel.se/".to_string()));
        v.width = 420.0;
        let narrow = texts(&v, &mut text);
        assert!(narrow.contains(&"begränsat läge".to_string()), "{narrow:?}");
        assert!(!narrow.iter().any(|t| t.starts_with("begränsat läge:")));
        v.width = 800.0;
        v.restriction = None;
        let alone = texts(&v, &mut text);
        assert!(alone.contains(&"begränsat läge".to_string()));
        assert!(!alone.iter().any(|t| t.starts_with("begränsat läge:")));
        // A trusted page has no marker, whatever the field says.
        v.restricted = false;
        v.restriction = Some("nyckeln saknas i DNS");
        assert!(!texts(&v, &mut text)
            .iter()
            .any(|t| t.starts_with("begränsat")));
    }

    /// SPEC-11.3.4: a page whose 3D world was left out for want of a GPU
    /// has its marker in the address field.
    #[test]
    fn spec_11_3_4_the_chrome_says_the_page_needs_a_gpu() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let tabs = vec![TabInfo {
            id: 1,
            title: "Hopp 3D".into(),
            loading: false,
        }];
        let mut address = AddressField::new();
        address.set_committed("vy://hopp3d.example/");
        let shows = |v: &View<'_>, says: &str, text: &mut TextEngine| {
            vy_dl::decode(&draw(v, text, &styles).0)
                .unwrap()
                .iter()
                .any(|op| matches!(op, vy_dl::Op::Text { text, .. } if text == says.as_bytes()))
        };
        let mut v = view(&tabs, &address);
        assert!(!shows(&v, NEEDS_GPU, &mut text));
        assert!(!shows(&v, TOO_SLOW, &mut text));
        v.needs_gpu = true;
        assert!(shows(&v, NEEDS_GPU, &mut text));
        // On a graphics card that takes too long the marker says that, and
        // not that there is none.
        v.needs_gpu = false;
        v.too_slow = true;
        assert!(shows(&v, TOO_SLOW, &mut text));
        assert!(!shows(&v, NEEDS_GPU, &mut text));
        v.too_slow = false;
        v.needs_gpu = true;
        v.restricted = true;
        v.width = 560.0;
        assert!(
            shows(&v, NEEDS_GPU, &mut text),
            "beside the restricted marker"
        );
    }

    /// SPEC-9.1.3: a sandbox that is not whole has its marker in the
    /// address field, beside the restricted one, and takes its room from
    /// the address like the other pills: the reason gives way first.
    #[test]
    fn spec_9_1_3_sandbox_marker_in_the_chrome() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let tabs = vec![TabInfo {
            id: 1,
            title: "Sida".into(),
            loading: false,
        }];
        let mut address = AddressField::new();
        address.set_committed("vy://exempel.se/");
        let texts = |v: &View<'_>, text: &mut TextEngine| -> Vec<String> {
            vy_dl::decode(&draw(v, text, &styles).0)
                .unwrap()
                .iter()
                .filter_map(|op| match op {
                    vy_dl::Op::Text { text, .. } => {
                        Some(String::from_utf8_lossy(text).into_owned())
                    }
                    _ => None,
                })
                .collect()
        };
        let mut v = view(&tabs, &address);
        assert!(!texts(&v, &mut text)
            .iter()
            .any(|t| t.starts_with("sandlåda")));
        v.sandbox = Some(crate::sandbox::MARKER_PARTIAL);
        assert!(texts(&v, &mut text).contains(&"sandlåda: delvis".to_string()));
        v.restricted = true;
        v.restriction = Some("nyckeln saknas i DNS");
        v.width = 800.0;
        let both = texts(&v, &mut text);
        assert!(both.contains(&"sandlåda: delvis".to_string()), "{both:?}");
        assert!(both.contains(&"begränsat läge: nyckeln saknas i DNS".to_string()));
        v.width = 560.0;
        let narrow = texts(&v, &mut text);
        assert!(
            narrow.contains(&"sandlåda: delvis".to_string()),
            "{narrow:?}"
        );
        assert!(narrow.contains(&"begränsat läge".to_string()), "{narrow:?}");
        v.sandbox = Some(crate::sandbox::MARKER_OFF);
        assert!(texts(&v, &mut text).contains(&"sandlåda: av".to_string()));
    }

    /// SPEC-E.2.5: while the mouse is locked the address field carries
    /// the marker that says so and that Escape lets go, first from the
    /// right and inside the field, where no page draws; without a lock it
    /// is not there.
    #[test]
    fn spec_e_2_5_the_chrome_says_the_mouse_is_locked() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let tabs = vec![TabInfo {
            id: 1,
            title: "Arena".into(),
            loading: false,
        }];
        let address = AddressField::default();
        let mut v = view(&tabs, &address);
        let (_, plain) = draw(&v, &mut text, &styles);
        assert_eq!(plain.locked, None);
        v.locked = true;
        v.badges = &[("net", true)];
        let (list, layout) = draw(&v, &mut text, &styles);
        let marker = layout.locked.expect("the marker");
        assert!(LOCKED.contains("Esc"));
        assert!(layout.address.contains(marker.x, marker.y + 1.0));
        assert!(marker.right() <= layout.address.right());
        assert!(marker.y + marker.h <= layout.page.y, "above the page");
        assert!(
            layout.badges.iter().all(|(_, r)| r.right() <= marker.x),
            "first from the right"
        );
        let ops = vy_dl::decode(&list).unwrap();
        assert!(ops
            .iter()
            .any(|op| matches!(op, vy_dl::Op::Text { text, .. }
            if String::from_utf8_lossy(text).contains("musen är låst"))));
    }
    fn drawn_texts(list: &[u8]) -> Vec<String> {
        vy_dl::decode(list)
            .unwrap()
            .iter()
            .filter_map(|op| match op {
                vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
                _ => None,
            })
            .collect()
    }

    /// What a question about identity shows in a row `width` wide: who
    /// asks, what the site is told, and the two answers.
    fn row_shown(text: &mut TextEngine, styles: &Styles, ask: &Ask<'_>, width: f32) -> Vec<String> {
        let (list, w, h) = draw_dialog(text, styles, ask, width);
        assert_eq!((w, h), (width, DIALOG_H));
        let shown = drawn_texts(&list);
        assert_eq!(shown.len(), 4, "{shown:?}");
        let (who, what) = ask.row_lines();
        assert!(
            who.contains(&shown[0]),
            "{width}: {:?} is no wording",
            shown[0]
        );
        assert!(
            what.contains(&shown[1]),
            "{width}: {:?} is no wording",
            shown[1]
        );
        shown
    }

    /// SPEC-G.2.1, SPEC-G.2.7: the question whether a page may know who
    /// the user is says which site asks and what the site is told: the
    /// name, the account's number and the service. It stands in the
    /// shell's own row in two lines, and at every width the first names
    /// the site and the second says the three, in a wording that has
    /// room whole. When the publisher is not confirmed, every wording of
    /// the first line says so. Its answers are those of any question.
    #[test]
    fn spec_g_2_1_the_question_says_who_asks_and_what_is_told() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        for unconfirmed in [false, true] {
            let ask = Ask::Identity {
                host: "spel.example",
                name: "ada",
                service: "id.exempel.test",
                unconfirmed,
            };
            let whole = ask.question();
            for part in ["spel.example", "ada", "id.exempel.test", "kontonummer"] {
                assert!(whole.contains(part), "{part}: {whole}");
            }
            assert_eq!(whole.contains("Obekräftad"), unconfirmed, "{whole}");
            let (who, what) = ask.row_lines();
            for w in &who {
                assert!(w.contains("spel.example"), "{w}");
                assert_eq!(w.to_lowercase().contains("bekräftad"), unconfirmed, "{w}");
            }
            for w in &what {
                let lower = w.to_lowercase();
                assert!(
                    lower.contains("namn") && lower.contains("konto") && lower.contains("tjänst"),
                    "{w}"
                );
            }
            assert_eq!(ask.answers(), ("Tillåt", "Neka"));
            for width in [1280.0, 800.0, 480.0] {
                let shown = row_shown(&mut text, &styles, &ask, width);
                assert_eq!(shown[2..], ["Tillåt", "Neka"]);
            }
        }
    }

    /// SPEC-11.3.8: the window is no narrower than a question needs. In
    /// the narrowest, both lines of every question are whole wordings
    /// (`row_shown`), for the longest name of a site, the longest name
    /// of an account and a publisher that is not confirmed; the first
    /// line names the site by its end and says that the publisher is not
    /// confirmed (review 0070:4, 0071:10).
    #[test]
    fn spec_11_3_8_the_narrowest_window_has_room_for_the_question() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        assert_eq!(MIN_WINDOW_W, 480.0);
        let host = format!("spel.example.{}.annan.test", "a".repeat(56));
        let origin = format!("vy://{host}");
        for name in ["ada", "abcdefghijklmnopqrst"] {
            let ask = Ask::Identity {
                host: &host,
                name,
                service: "id.exempel.test",
                unconfirmed: true,
            };
            let shown = row_shown(&mut text, &styles, &ask, MIN_WINDOW_W);
            assert!(
                shown[0].starts_with("Obekräftad: ….annan.test"),
                "{shown:?}"
            );
        }
        for ask in [
            Ask::Capability(&host, "persist_frame"),
            Ask::Capability(&host, "hires_time"),
            Ask::Unconfirmed(&host),
            Ask::ClearStorage(&origin),
        ] {
            let shown = row_shown(&mut text, &styles, &ask, MIN_WINDOW_W);
            assert!(shown[0].contains("….annan.test"), "{shown:?}");
        }
    }

    /// SPEC-G.2.1, SPEC-11.3.8: a site with a long name is named by
    /// the end of it, which is the part that says whose the site is, in
    /// every wording of the line that says who asks, for both questions
    /// and at every width (review 0069:5). The end is whole labels: cut
    /// inside one, a name would read as a site of another's (review
    /// 0070:2). A label too long for the row is shown by its start.
    #[test]
    fn spec_g_2_1_a_long_name_is_named_by_its_end() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        assert_eq!(host_tail("spel.example", 24), "spel.example");
        let host = format!("spel.example.{}.annan.test", "a".repeat(56));
        for most in [12, 24, 48] {
            assert_eq!(host_tail(&host, most), "….annan.test");
        }
        let bank = "bank.example.attacker.test";
        assert_eq!(host_tail(bank, 24), "….example.attacker.test");
        assert_eq!(host_tail(bank, 16), "….attacker.test");
        assert_eq!(host_tail(bank, 12), "….atta….test");
        let long = format!("{}storbanken.test", "x".repeat(20));
        assert_eq!(host_tail(&long, 16), "xxxxxxxxxx….test");
        assert_eq!(host_tail("127.0.0.1:20555", 12), "….0.1:20555");
        assert_eq!(host_tail("enlångvärdutanpunkt", 8), "…anpunkt");
        // The last label is whole whatever room there is: never the
        // start of the name (review 0071:2).
        let far = "bank.example.attacker.international";
        assert_eq!(host_tail(far, 24), "….attacker.international");
        assert_eq!(host_tail(far, 12), "….international");
        assert_eq!(host_tail("attacker.test:8443", 12), "a….test:8443");
        assert_eq!(host_tail("a.attacker.test:8443", 12), "….test:8443");
        for most in 8..40 {
            for host in [host.as_str(), bank, long.as_str(), far] {
                let tail = host_tail(host, most);
                let last = host.rsplit('.').next().unwrap();
                assert!(tail.ends_with(last), "{most}: {tail}");
                assert!(
                    tail.chars().count() <= most.max(last.len() + 2),
                    "{most}: {tail}"
                );
                assert!(!tail.contains("…storbanken"), "{tail}");
            }
        }
        for unconfirmed in [false, true] {
            let asks = [
                Ask::Identity {
                    host: &host,
                    name: "ada",
                    service: "id.exempel.test",
                    unconfirmed,
                },
                Ask::Login {
                    host: &host,
                    unconfirmed,
                },
            ];
            for ask in asks {
                for w in ask.row_lines().0 {
                    assert!(w.contains(".annan.test"), "{w}");
                    assert!(!w.contains("spel.example"), "the start is what goes: {w}");
                }
                for width in [1280.0, 800.0, 480.0] {
                    let shown = row_shown(&mut text, &styles, &ask, width);
                    assert!(shown[0].contains(".annan.test"), "{width}: {}", shown[0]);
                }
            }
        }
    }

    /// SPEC-11.3.11, SPEC-J.2.1: the questions of Brev stand in the
    /// shell's row and name the site in every wording, by the end of its
    /// name when it is long. The question about `messaging` says that the
    /// site is told who the user is and has letters sent and received in
    /// their name with keys that stay in the client; with nobody logged
    /// in its answers are to log in and no. The question about a peer
    /// names the account and its ID service, and says when its key is
    /// another than before.
    #[test]
    fn spec_11_3_11_the_questions_of_brev() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let host = format!("spel.example.{}.annan.test", "a".repeat(56));
        let asks = [
            Ask::Messaging {
                host: &host,
                name: "ada",
                service: "id.exempel.test",
                unconfirmed: false,
                sealed: true,
            },
            Ask::MsgLogin {
                host: &host,
                unconfirmed: false,
            },
            Ask::Peer {
                host: &host,
                name: "bosse",
                service: "id.exempel.test",
                changed: false,
            },
            Ask::Peer {
                host: &host,
                name: "bosse",
                service: "id.exempel.test",
                changed: true,
            },
            Ask::Messaging {
                host: &host,
                name: "ada",
                service: "id.exempel.test",
                unconfirmed: true,
                sealed: false,
            },
            Ask::MsgLogin {
                host: &host,
                unconfirmed: true,
            },
        ];
        // A publisher DNS does not confirm is said to be so in every
        // wording (SPEC-J.2.1, SPEC-7.4.7, beslut 36).
        for ask in &asks[4..] {
            for w in ask.row_lines().0 {
                assert!(w.starts_with("Obekräftad"), "{w}");
            }
        }
        for ask in &asks {
            for w in ask.row_lines().0 {
                assert!(w.contains(".annan.test"), "{w}");
                assert!(!w.contains("spel.example"), "the start is what goes: {w}");
            }
            for width in [1280.0, 800.0, 480.0] {
                let shown = row_shown(&mut text, &styles, ask, width);
                assert!(shown[0].contains(".annan.test"), "{width}: {}", shown[0]);
            }
        }
        let first = |ask: &Ask<'_>| {
            let (who, what) = ask.row_lines();
            format!("{} {}", who[0], what[0])
        };
        let said = first(&asks[0]);
        for part in [
            "krypterade brev i ditt namn",
            "vem du är",
            "ada",
            "Nycklarna stannar här",
        ] {
            assert!(said.contains(part), "{said}");
        }
        assert_eq!(asks[0].answers(), ("Tillåt", "Neka"));
        assert!(
            first(&asks[1]).contains("inte inloggad"),
            "{}",
            first(&asks[1])
        );
        assert_eq!(asks[1].answers(), ("Logga in", "Nej"));
        let peer = first(&asks[2]);
        assert!(
            peer.contains("bosse") && peer.contains("id.exempel.test"),
            "{peer}"
        );
        assert!(!peer.contains("nyckel"), "{peer}");
        let changed = first(&asks[3]);
        assert!(changed.contains("annan nyckel än förut"), "{changed}");
        assert_eq!(asks[3].answers(), ("Skicka", "Avbryt"));
        // SPEC-K.2.10, SPEC-11.3.13 (granskning 0142, fynd 1): before a
        // forward, both accounts with their ID service at every width, so
        // that two of one name at two services are told apart.
        let forward = Ask::Forward {
            host: &host,
            from: ("bosse", "id.ett.test"),
            to: ("bosse", "id.tva.test"),
            via: None,
        };
        for width in [1280.0, 800.0, 480.0] {
            let shown = row_shown(&mut text, &styles, &forward, width);
            assert!(shown[0].contains(".annan.test"), "{shown:?}");
            assert!(
                shown[1].contains("id.ett") && shown[1].contains("id.tva"),
                "{shown:?}"
            );
        }
        let said = first(&forward);
        for part in [
            "från bosse hos id.ett",
            "bosse hos id.tva",
            "vidarebefordrat av dig",
        ] {
            assert!(said.contains(part), "{said}");
        }
        assert_eq!(forward.answers(), ("Skicka", "Avbryt"));
        // A forward the user got names who sent it too, at every width
        // (granskning 0142, fynd B): the first account is only its word.
        let again = Ask::Forward {
            host: &host,
            from: ("bosse", "id.ett.test"),
            to: ("bosse", "id.tva.test"),
            via: Some(("cilla", "id.tre.test")),
        };
        for width in [1280.0, 800.0, 480.0] {
            let shown = row_shown(&mut text, &styles, &again, width);
            assert!(shown[0].contains("skickat av cilla") || shown[0].contains("cilla hos id.tre"));
            assert!(
                shown[1].contains("id.ett") && shown[1].contains("id.tva"),
                "{shown:?}"
            );
        }
    }

    /// SPEC-9.6.1: the address field shows whose site it is whatever the
    /// length of the address. An address with room is shown whole; one
    /// without keeps its host and loses its path; and a host too long
    /// for the field is shown by its end, not its start (review 0069:5).
    #[test]
    fn spec_9_6_1_a_long_address_is_shown_by_the_end_of_its_host() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let s = styles.address;
        let short = "vy://spel.example/sida";
        assert_eq!(address_shown(&mut text, s, short, 400.0), short);
        let pathy = format!("vy://spel.example/{}", "sida/".repeat(30));
        assert_eq!(
            address_shown(&mut text, s, &pathy, 400.0),
            "vy://spel.example/…"
        );
        let host = format!("spel.example.{}.annan.test", "a".repeat(56));
        let long = format!("vy://{host}/");
        let shown = address_shown(&mut text, s, &long, 400.0);
        assert!(
            shown.starts_with("vy://…") && shown.ends_with(".annan.test"),
            "{shown}"
        );
        assert!(text.measure(s, 0.0, &shown).unwrap().w <= 400.0);
        // In the field itself, not edited.
        let tabs = vec![TabInfo {
            id: 1,
            title: "Sida".into(),
            loading: false,
        }];
        let mut address = AddressField::default();
        address.set_committed(&long);
        let (list, _) = draw(&view(&tabs, &address), &mut text, &styles);
        let drawn = drawn_texts(&list);
        assert!(
            drawn.iter().any(|t| t.ends_with(".annan.test")),
            "{drawn:?}"
        );
        assert!(
            drawn.iter().all(|t| !t.contains("spel.example")),
            "{drawn:?}"
        );
    }

    /// SPEC-G.2.1, SPEC-G.2.7: with nobody logged in the question says
    /// which site asks and that nobody is logged in, and its two answers
    /// are to log in and no: a no can be given without an identity.
    /// When the publisher is not confirmed, every wording of the first
    /// line says so.
    #[test]
    fn spec_g_2_1_with_nobody_logged_in_the_answers_are_login_and_no() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        for unconfirmed in [false, true] {
            let ask = Ask::Login {
                host: "spel.example",
                unconfirmed,
            };
            assert_eq!(ask.answers(), ("Logga in", "Nej"));
            let whole = ask.question();
            assert!(whole.contains("spel.example") && whole.contains("inte inloggad"));
            let (who, what) = ask.row_lines();
            for w in &who {
                assert!(w.contains("spel.example"), "{w}");
                assert_eq!(w.to_lowercase().contains("bekräftad"), unconfirmed, "{w}");
            }
            assert!(who[..3].iter().all(|w| w.contains("vem du är")));
            for w in &what {
                assert!(w.to_lowercase().contains("inte inloggad"), "{w}");
            }
            for width in [1280.0, 800.0, 480.0] {
                let shown = row_shown(&mut text, &styles, &ask, width);
                assert_eq!(shown[2..], ["Logga in", "Nej"]);
            }
        }
    }

    /// SPEC-G.2.5: the account button stands right of the address field,
    /// in the shell's own row and outside the field; a client that holds
    /// no identity has none and its chrome is as before. The panel lies
    /// over the tab strip and the row, with every part inside it and
    /// none where an answer of a question stands; of the password it
    /// draws a dot for each character and nothing else.
    #[test]
    fn spec_g_2_5_the_account_button_and_the_panel_are_the_shells() {
        let mut text = TextEngine::new();
        let styles = Styles::register(&mut text);
        let tabs = vec![TabInfo {
            id: 1,
            title: "Arena".into(),
            loading: false,
        }];
        let address = AddressField::default();
        let mut v = view(&tabs, &address);
        let (plain_list, plain) = draw(&v, &mut text, &styles);
        assert_eq!((plain.account, plain.panel), (None, None));

        let named = account_label("ada");
        v.account = Some(&named);
        let (list, layout) = draw(&v, &mut text, &styles);
        let button = layout.account.expect("the button");
        assert!(drawn_texts(&list).contains(&"Vy-ID: ada".to_string()));
        assert!(button.x >= layout.address.right(), "outside the field");
        assert!(button.right() <= v.width - 4.0);
        assert!(button.bottom() <= layout.page.y, "above the page");
        assert!(layout.address.w < plain.address.w);
        assert!(layout.address.w >= MIN_ADDRESS_ROOM);
        assert_eq!(layout.page, plain.page, "the page is where it was");
        v.account = Some(ACCOUNT_NOBODY);
        let (list, _) = draw(&v, &mut text, &styles);
        assert!(drawn_texts(&list).contains(&ACCOUNT_NOBODY.to_string()));
        // With no room for its words the button says what it is.
        v.width = 300.0;
        let (list, narrow) = draw(&v, &mut text, &styles);
        assert!(narrow.account.is_some_and(|r| r.right() <= 296.0));
        assert!(drawn_texts(&list).contains(&"Vy-ID".to_string()));
        v.width = 800.0;
        v.account = None;
        let (again, _) = draw(&v, &mut text, &styles);
        assert_eq!(again, plain_list, "no identity: the chrome as before");

        // The panel: over the tab strip and the row from edge to edge,
        // and nowhere in the page's area (review 0070:9). In the same
        // place whether a question is asked or not and whether the find
        // bar is there or not, at every width a window has.
        for (form, ask, find, width) in [
            (true, false, false, 800.0),
            (false, false, false, 800.0),
            (true, true, true, MIN_WINDOW_W),
            (false, true, true, 1920.0),
        ] {
            v.width = width;
            v.panel = Some(form);
            v.find = find;
            v.ask = ask.then_some(Ask::Capability("spel.example", "clipboard"));
            let (_, layout) = draw(&v, &mut text, &styles);
            let panel = layout.panel.expect("the panel");
            assert_eq!(panel, Rect::new(0.0, 0.0, width, PANEL_H));
            assert_eq!(panel.bottom(), layout.page.y, "above the page");
            let parts = layout.panel_parts;
            let mut inside = vec![parts.close];
            if form {
                inside.extend(parts.fields);
                inside.extend([parts.login, parts.register]);
                assert_eq!(parts.logout, Rect::default());
            } else {
                inside.push(parts.logout);
                assert_eq!(parts.login, Rect::default());
                assert_eq!(parts.fields, [Rect::default(); 3]);
            }
            for r in &inside {
                assert!(r.w > 0.0 && r.h > 0.0, "{r:?}");
                assert!(
                    r.x >= panel.x
                        && r.right() <= panel.right()
                        && r.y >= panel.y
                        && r.bottom() <= panel.bottom(),
                    "{r:?} in {panel:?}"
                );
            }
            // Nothing of the panel that takes a click lies where an
            // answer of a question stands (review 0071:4).
            let (allow, deny) = dialog_buttons(width - 8.0);
            for r in &inside {
                let under = |a: Rect| {
                    let a = Rect::new(a.x + 4.0, a.y + TAB_STRIP_H + 2.0, a.w, a.h);
                    !(a.right() <= r.x
                        || r.right() <= a.x
                        || a.bottom() <= r.y
                        || r.bottom() <= a.y)
                };
                assert!(!under(allow) && !under(deny), "{r:?} under an answer");
            }
            for (i, a) in inside.iter().enumerate() {
                for b in &inside[i + 1..] {
                    let apart = a.right() <= b.x
                        || b.right() <= a.x
                        || a.bottom() <= b.y
                        || b.bottom() <= a.y;
                    assert!(apart, "{a:?} and {b:?} overlap");
                }
            }
        }

        // What the form draws.
        let mut service = AddressField::default();
        service.set_committed("id.exempel.test");
        let mut name = AddressField::default();
        name.set_committed("ada");
        let form = PanelView::Form {
            service: &service,
            name: &name,
            password_chars: 7,
            password_focused: true,
            asked_by: Some("spel.example"),
            note: "Fel namn eller lösenord.",
            busy: false,
        };
        let (list, w, h) = draw_panel(&mut text, &styles, &form, 800.0);
        assert_eq!((w, h), (800.0, PANEL_H));
        let shown = drawn_texts(&list);
        for part in [
            "Vy-ID hos",
            "spel.example frågar.",
            "id.exempel.test",
            "ada",
            "•••••••",
            "Fel namn eller lösenord.",
            "Logga in",
            "Skapa konto",
            "Avbryt",
        ] {
            assert!(shown.iter().any(|s| s == part), "{part}: {shown:?}");
        }
        // With nothing to say of a try, it says why it is here; and in
        // the narrowest window every field has its name and its room.
        let asked = PanelView::Form {
            service: &service,
            name: &name,
            password_chars: 0,
            password_focused: false,
            asked_by: Some("spel.example"),
            note: "",
            busy: false,
        };
        let (list, _, _) = draw_panel(&mut text, &styles, &asked, MIN_WINDOW_W);
        let shown = drawn_texts(&list);
        let parts = ["spel.example frågar.", "Namn", "Lösenord (bara här)"];
        for part in parts.into_iter().chain(["id.exempel.test", "ada"]) {
            assert!(shown.iter().any(|s| s == part), "{part}: {shown:?}");
        }
        // A service with a long name is shown by its end while its
        // field does not have the keys.
        let mut long = AddressField::default();
        long.set_committed(&format!("id.{}.annan.test", "a".repeat(60)));
        let long = PanelView::Form {
            service: &long,
            name: &name,
            password_chars: 0,
            password_focused: false,
            asked_by: None,
            note: "",
            busy: false,
        };
        let (list, _, _) = draw_panel(&mut text, &styles, &long, MIN_WINDOW_W);
        assert!(drawn_texts(&list).contains(&"….annan.test".to_string()));
        let who = PanelView::Who {
            name: "ada",
            service: "id.exempel.test",
            account: "0123 4567 89ab cdef …",
            note: "ID-tjänsten ger inget nytt certifikat.",
        };
        let (list, _, h) = draw_panel(&mut text, &styles, &who, 800.0);
        // As large as the form: a page learns nothing from the panel's
        // size (review 0069:6).
        assert_eq!(h, PANEL_H);
        let shown = drawn_texts(&list);
        assert!(shown.contains(&"Inloggad som ada".to_string()), "{shown:?}");
        assert!(shown.iter().any(|s| s.contains("inget nytt certifikat")));
        assert!(shown.iter().any(|s| s.contains("0123 4567 89ab cdef")));
        assert!(shown.contains(&"Logga ut".to_string()));
        // Both are opaque from edge to edge: the first thing drawn
        // covers the whole panel.
        for view in [form, who] {
            let (list, w, h) = draw_panel(&mut text, &styles, &view, 800.0);
            let ops = vy_dl::decode(&list).unwrap();
            assert!(
                matches!(ops[0], vy_dl::Op::Rect { x, y, w: rw, h: rh, color, .. }
                    if (x, y, rw, rh) == (0.0, 0.0, w, h) && color & 0xFF == 0xFF),
                "{:?}",
                ops[0]
            );
        }
    }
}
