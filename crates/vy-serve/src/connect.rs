//! What a person does with an assistant from the browser they are logged in
//! in (`docs/bygg/README.md`, "En länk och en nyckel"): approve one that
//! asks, make a key for one that takes keys, and see and remove what is
//! theirs. The pages are `/bygg` and `/logga-in` (`bygg.mjs`, `konto.mjs`).
//!
//! `POST /_vy/sidor/browser`: the version, what is asked (one byte), 16
//! bytes that name something, a text with its length in one byte first,
//! the number of the account the page shows (412 when somebody else has
//! logged in there since), and then the browser's web key, a nonce of the ID service's and the
//! key's signature over it all ([`vy_id::tag::SITE`]). So every request is
//! the browser's own and works once, and no other site's page can make one.
//! What would let somebody who only borrows the computer stay in the
//! account (approving an assistant, making a key), and what cannot be
//! undone (removing a page), needs a browser that was logged in within ten
//! minutes ([`vy_id::service::FRESH_S`]): 401 otherwise, and the page asks
//! for the passkey again.
//!
//! Approving is done in the browser that the assistant's own page was
//! opened in, and that browser is sent on with the code, as an OAuth
//! consent page does. Whoever hands their own request to somebody else
//! gets nothing for it: the code goes to the other's browser, and the
//! assistant's client refuses one it did not ask for there (`state`).

use crate::registret::{place_of, How};
use crate::sidor::Who;
use crate::{sidor_text as text, Reply, Site};
use serde_json::{json, Value};

/// Where the browser asks.
pub const BROWSER_PATH: &str = "/_vy/sidor/browser";
/// The page of it.
pub const BYGG_PAGE: &str = "/bygg";

/// What can be asked, by its byte.
const LOOK: u8 = 1;
const ALLOW: u8 = 2;
const DENY: u8 = 3;
const NEW_KEY: u8 = 4;
const STATE: u8 = 5;
const REMOVE_ASSISTANT: u8 = 6;
const REMOVE_PAGE: u8 = 7;
const REMOVE_KEY: u8 = 8;
/// The register (`registret.rs`), for the site's owner: all of it, an
/// address on another server written in, and one struck out.
const ALL: u8 = 9;
const WRITE_IN: u8 = 10;
const STRIKE: u8 = 11;

/// The most characters of a key's name.
const LABEL: usize = 40;

fn answer(v: &Value) -> Reply {
    Reply::new(
        200,
        v.to_string().into_bytes(),
        "application/json; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

impl Site {
    /// Answer [`BROWSER_PATH`] at `now` (milliseconds since 1970).
    pub(crate) fn browser_asks(&self, method: &str, body: &[u8], now: u64) -> Reply {
        if self.sidor.zone().is_none() {
            return text(404, "not found");
        }
        if method != "POST" {
            return text(405, "method not allowed").header("Allow", "POST");
        }
        let parsed = || {
            let (&[version, what], rest) = body.split_first_chunk::<2>()?;
            let (arg, rest) = rest.split_first_chunk::<16>()?;
            let (&len, rest) = rest.split_first()?;
            let label = std::str::from_utf8(rest.get(..usize::from(len))?).ok()?;
            (version == 1).then_some((what, *arg, label, 2 + 16 + 1 + usize::from(len)))
        };
        let Some((what, arg, label, asked)) = parsed() else {
            return text(400, "malformed");
        };
        let (who, fresh) = match self.id.browser(body, asked, now) {
            Ok((uid, name, fresh)) => (Who { uid, name }, fresh),
            Err(no) => return no,
        };
        if matches!(what, ALLOW | NEW_KEY | REMOVE_PAGE) && !fresh {
            return text(401, "log in again first");
        }
        match what {
            LOOK => {
                let mut inner = self.mcp.inner();
                match (inner.asks(&arg, now), inner.callback(&arg)) {
                    (Some(client), Some(at)) => {
                        answer(&json!({ "client": client, "at": at, "name": who.name }))
                    }
                    _ => text(410, "the request is over: begin again in the assistant"),
                }
            }
            ALLOW => self.allow(&who, &arg, now),
            DENY => {
                let Some(server) = self.mcp.server() else {
                    return text(404, "not found");
                };
                match server.deny(&mut self.mcp.inner(), &arg) {
                    Some(to) => answer(&json!({ "to": to })),
                    None => text(410, "the request is over: begin again in the assistant"),
                }
            }
            NEW_KEY => {
                let label: String = label.chars().filter(|c| !c.is_control()).collect();
                let label = label.trim();
                if label.is_empty() || label.chars().count() > LABEL {
                    return text(400, "a key has a name of at most 40 characters");
                }
                match self.sidor.assistant_key(&who, label, now) {
                    Ok(key) => answer(&json!({ "key": key })),
                    Err(no) => no,
                }
            }
            STATE => self.browser_state(&who, now),
            REMOVE_ASSISTANT => {
                let id: [u8; 8] = arg[..8].try_into().expect("8 of 16");
                if self.sidor.assistant_remove(&who.uid, &id) {
                    self.browser_state(&who, now)
                } else {
                    text(404, "no such assistant")
                }
            }
            REMOVE_KEY => {
                let id: [u8; 8] = arg[..8].try_into().expect("8 of 16");
                if self.sidor.key_remove(&who.uid, &id) {
                    self.browser_state(&who, now)
                } else {
                    text(404, "no such key")
                }
            }
            REMOVE_PAGE => {
                let r = self.sidor.unpublish_for(&who, label);
                if r.status == 200 {
                    self.browser_state(&who, now)
                } else {
                    r
                }
            }
            // Another is told that there is nothing, as on a site without one.
            ALL | WRITE_IN | STRIKE if !self.sidor.is_owner(&who.name) => text(404, "not found"),
            ALL => self.all_pages(),
            WRITE_IN => {
                // An address, and after a space what the page is called.
                let (at, title) = label.trim().split_once(' ').unwrap_or((label.trim(), ""));
                let Some(at) = place_of(at) else {
                    return text(
                        400,
                        "not an address: vy://host/page or https://host/webb/page",
                    );
                };
                let said = (title, "");
                let registret = &self.sidor.registret;
                registret.saw(How::Elsewhere, &at, said, true, now / 1000);
                self.all_pages()
            }
            STRIKE => {
                if self.sidor.registret.strikes(label) {
                    self.all_pages()
                } else {
                    text(404, "no such line")
                }
            }
            _ => text(400, "malformed"),
        }
    }

    /// What `/alla` shows: every page there has been, the latest first.
    fn all_pages(&self) -> Reply {
        let pages: Vec<Value> = self
            .sidor
            .registret
            .all()
            .iter()
            .map(|(at, e)| {
                // An account's page is on this site; any other says where.
                let open = match at.strip_prefix('~') {
                    Some(own) => own.split_once('/').and_then(|(label, page)| {
                        self.sidor.addresses(label, page).into_iter().next()
                    }),
                    // Somebody's page is at the same address in a browser.
                    None => at.split_once('/').map(|(host, page)| match page {
                        "" => format!("https://{host}/"),
                        p if p.starts_with('~') => format!("https://{host}/{p}"),
                        p => format!("https://{host}/webb/{p}"),
                    }),
                };
                json!({
                    "at": at, "how": e.how.word(), "title": e.title, "who": e.who,
                    "first": e.first, "last": e.last, "times": e.times, "gone": e.gone,
                    "open": open.filter(|_| !e.gone && e.how != How::Built),
                })
            })
            .collect();
        answer(&json!({ "pages": pages, "full": self.sidor.registret.full() }))
    }

    /// The assistant that asked with `handle` is `who`'s: where the
    /// browser goes with its code.
    fn allow(&self, who: &Who, handle: &[u8; 16], now: u64) -> Reply {
        let gone = || text(410, "the request is over: begin again in the assistant");
        let Some(server) = self.mcp.server() else {
            return text(404, "not found");
        };
        let mut inner = self.mcp.inner();
        let Some((client, client_id)) = inner.client_of(handle, now) else {
            return gone();
        };
        let id = match self.sidor.assistant_begin(who, &client, &client_id, now) {
            Ok(id) => id,
            Err(no) => return no,
        };
        match server.allow(&mut inner, handle, who.clone(), id, now) {
            Some(to) => answer(&json!({ "to": to })),
            None => {
                self.sidor.assistant_remove(&who.uid, &id);
                gone()
            }
        }
    }

    /// What `/bygg` shows: whether the site builds now, the link for an
    /// assistant, the assistants and keys, and the pages.
    fn browser_state(&self, who: &Who, now: u64) -> Reply {
        let label = crate::sidor_label(&who.name);
        let hex = |id: &[u8; 8]| vy_manifest::hex(id);
        let assistants: Vec<Value> = self
            .sidor
            .assistants_of(&who.uid, now)
            .iter()
            .map(|a| {
                json!({
                    "id": hex(&a.id), "client": a.client, "key": a.is_key(),
                    "created": a.created, "used": a.used,
                })
            })
            .collect();
        // Keys made in VyberWeb, on the page `publicera`: they publish too.
        let keys: Vec<Value> = self
            .sidor
            .keys_of(&who.uid)
            .iter()
            .map(|(id, created, used)| json!({ "id": hex(id), "created": created, "used": used }))
            .collect();
        let pages: Vec<Value> = self
            .sidor
            .listing(who)
            .map(|l| l.pages)
            .unwrap_or_default()
            .iter()
            .map(|p| {
                json!({
                    "name": p.name, "title": p.title, "published": p.when,
                    "at": self.sidor.addresses(&label, &p.name),
                })
            })
            .collect();
        answer(&json!({
            "name": who.name,
            "owner": self.sidor.is_owner(&who.name),
            "builds": self.bygg.is_ready(),
            "may": self.sidor.refusal(&who.name).is_none(),
            "link": self.mcp.server().map(|s| s.resource()),
            "assistants": assistants,
            "keys": keys,
            "pages": pages,
            "mine": self.sidor.addresses(&label, "").first(),
        }))
    }
}
