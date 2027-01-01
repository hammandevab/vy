//! The smithy (`docs/bygg/README.md`, smedjan): a recipe in words goes in,
//! and a figure or a place with all its files comes out. The smithy is a
//! service of its own (`VY_SMEDJA_URL`), which the site alone reaches, over a
//! private network and with a key (`VY_SMEDJA_KEY`). The site holds the rest:
//! who may forge, the queue, the limits, and the draft the files are put in.
//!
//! It is the assistant's (`mcp/tools.rs`: `vy_recipe_guide`, `vy_smith`), and
//! there is nothing of it on the web. Without an address and a key it is off,
//! and the two tools are not there.
//!
//! What the smithy answers is another program's word: every name, number and
//! length of it is tried here ([`Thing::read`]) before it is put in a page.
//! Nothing of a recipe or a key is logged.

use crate::bygg::{Drafts, Meter, KEEP_MS};
use crate::mcp::forged::{add, Thing};
use crate::sidor::Who;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use vy_bygg::wire::Request;

/// The longest recipe, in bytes: the smithy's own limit.
pub const MAX_RECIPE: usize = 32 * 1024;
/// The most forgings waiting, of all accounts.
pub const QUEUE: usize = 8;
/// The most forgings kept, waiting and done.
pub const MAX_JOBS: usize = 32;
/// The most bytes of the smithy's answer: 8 MiB of files and a picture, in
/// base64.
const MAX_ANSWER_BYTES: usize = 16 * 1024 * 1024;
/// The most bytes of its picture.
const MAX_PICTURE: usize = 3 * 1024 * 1024;
/// How long it may take to answer: its own limit for one recipe (900 s) and
/// some.
const TIMEOUT: Duration = Duration::from_secs(1000);
/// How long the guide is kept before it is fetched again.
const GUIDE_KEPT: Duration = Duration::from_secs(600);
/// How long it is before one that did not come is asked for again: until then
/// nobody waits for a smithy that does not answer.
const GUIDE_AGAIN: Duration = Duration::from_secs(20);

/// The smithy's key: never written out, not even by `{:?}`.
#[derive(Clone, PartialEq, Eq)]
pub struct SmedjaKey(String);

impl SmedjaKey {
    /// The key in `text`: 32 to 256 characters of ASCII with no space.
    pub fn new(text: &str) -> Option<SmedjaKey> {
        let t = text.trim();
        let fine = (32..=256).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_graphic());
        fine.then(|| SmedjaKey(t.to_string()))
    }
}

impl std::fmt::Debug for SmedjaKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SmedjaKey(..)")
    }
}

/// Something wrong with a recipe: the line, what, and what to write instead.
pub(crate) type Fault = (Option<u64>, String, String);

/// What came of a recipe.
pub(crate) enum Outcome {
    /// It does not hold.
    Refused(Vec<Fault>),
    /// Something else than the recipe is wrong.
    Failed(String),
    /// It was forged, or sketched.
    Forged(Forged),
}

/// What was forged.
pub(crate) struct Forged {
    /// A figure, or else a place.
    pub(crate) figure: bool,
    /// Its name.
    pub(crate) name: String,
    /// A figure's movements: name, seconds, metres a round.
    pub(crate) moves: Vec<(String, f64, f64)>,
    /// What the smithy wants said about it.
    pub(crate) notes: Vec<String>,
    /// How long it took.
    pub(crate) seconds: f64,
    /// The picture, a PNG.
    pub(crate) picture: Vec<u8>,
    /// The page with it in; none for a sketch.
    pub(crate) draft: Option<Draft>,
}

/// The page a thing was put in.
pub(crate) struct Draft {
    /// The job to build from.
    pub(crate) job: String,
    /// The bytes of the thing's files, and of all the page's resources.
    pub(crate) bytes: (usize, usize),
    /// The page's own resources that have another number now: path, before,
    /// now.
    pub(crate) moved: Vec<(String, usize, usize)>,
}

/// What is asked of the smithy.
pub(crate) struct Order {
    /// The recipe.
    pub(crate) recipe: String,
    /// The page to put it in; none for a sketch, which is a picture only.
    pub(crate) page: Option<Arc<Request>>,
}

struct Job {
    owner: [u8; 16],
    finished: Option<u64>,
    /// What to forge; taken when it is begun.
    order: Option<Order>,
    outcome: Option<Arc<Outcome>>,
}

#[derive(Default)]
struct Inner {
    jobs: HashMap<[u8; 16], Job>,
    queue: VecDeque<[u8; 16]>,
    started: Meter,
}

impl Inner {
    fn prune(&mut self, now: u64) {
        self.jobs
            .retain(|_, j| j.finished.is_none_or(|t| t + KEEP_MS > now));
        self.started.prune(now);
    }

    fn forget_oldest_done(&mut self) -> bool {
        let done = self.jobs.iter().filter(|(_, j)| j.finished.is_some());
        let oldest = done.min_by_key(|(_, j)| j.finished).map(|(id, _)| *id);
        oldest.is_some_and(|id| self.jobs.remove(&id).is_some())
    }
}

/// When the smithy's guide is to be fetched again, and as it was last, or why
/// there is none.
type Guide = Option<(Instant, Result<Arc<Value>, String>)>;

struct Shared {
    url: String,
    key: SmedjaKey,
    drafts: Drafts,
    inner: Mutex<Inner>,
    wake: Condvar,
    stop: AtomicBool,
    guide: Mutex<Guide>,
}

impl Shared {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ask(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        most: usize,
        timeout: Duration,
    ) -> Result<(u16, Value), String> {
        let bearer = format!("Bearer {}", self.key.0);
        let head = [("Authorization", bearer.as_str())];
        // Why there is no answer has the smithy's address in it, which is
        // nobody's business but the operator's.
        let (status, body) =
            vy_bygg::wire::http(method, &self.url, path, &head, body, most, timeout)
                .map_err(|_| "no connection, or no answer in time")?;
        let v = serde_json::from_slice(&body).map_err(|_| format!("it answered {status}"))?;
        Ok((status, v))
    }
}

/// Where a forging is.
pub(crate) enum Stage {
    /// So many wait before it.
    Waiting(usize),
    /// It is being forged.
    Forging,
    /// This came of it.
    Done(Arc<Outcome>),
}

/// The site's way to the smithy, when it has one.
pub(crate) struct Smedja {
    shared: OnceLock<Arc<Shared>>,
}

impl Drop for Smedja {
    fn drop(&mut self) {
        if let Some(s) = self.shared.get() {
            s.stop.store(true, Ordering::SeqCst);
            s.wake.notify_all();
        }
    }
}

const OFF: &str = "the site has no smithy";
const NO_JOB: &str = "no such job";

impl Smedja {
    pub(crate) fn new() -> Smedja {
        Smedja {
            shared: OnceLock::new(),
        }
    }

    /// Forge with the smithy at `url` (`http://<host>[:<port>]`) and its
    /// `key`, one recipe at a time on a thread of its own, so that no build
    /// waits for one; what it makes is kept in `drafts`.
    pub(crate) fn open(&self, url: &str, key: SmedjaKey, drafts: Drafts) -> Result<(), String> {
        let shared = self.open_quiet(url, key, drafts)?;
        std::thread::spawn(move || dispatch(&shared));
        Ok(())
    }

    fn open_quiet(&self, url: &str, key: SmedjaKey, drafts: Drafts) -> Result<Arc<Shared>, String> {
        let url = url.trim().trim_end_matches('/').to_string();
        if !url
            .strip_prefix("http://")
            .is_some_and(|h| !h.is_empty() && !h.contains(['/', '?', '#', '@']))
        {
            // The address may hold what is nobody's business: it is not said.
            return Err(
                "VY_SMEDJA_URL is not http://<host>[:<port>]: the smithy is reached over the private network"
                    .into(),
            );
        }
        let shared = Arc::new(Shared {
            url,
            key,
            drafts,
            inner: Mutex::new(Inner::default()),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            guide: Mutex::new(None),
        });
        if self.shared.set(Arc::clone(&shared)).is_err() {
            return Err("the smithy is on already".into());
        }
        Ok(shared)
    }

    /// Whether there is a smithy.
    pub(crate) fn on(&self) -> bool {
        self.shared.get().is_some()
    }

    /// The smithy's guide: `delar`, each a `titel` and a `text`, and
    /// `recept`, each a `namn`, a `slag`, `om` and a `text`. Kept a while; an
    /// old one is better than none when the smithy does not answer.
    pub(crate) fn guide(&self) -> Result<Arc<Value>, String> {
        let s = self.shared.get().ok_or(OFF)?;
        let mut kept = s.guide.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((until, g)) = &*kept {
            if Instant::now() < *until {
                return g.clone();
            }
        }
        let got = s
            .ask("GET", "/guide", b"", 1024 * 1024, Duration::from_secs(5))
            .and_then(|(status, v)| match status {
                200 if v["delar"].is_array() && v["recept"].is_array() => Ok(Arc::new(v)),
                _ => Err(format!("it answered {status}")),
            });
        let (after, g) = match (got, kept.take()) {
            (Ok(g), _) => (GUIDE_KEPT, Ok(g)),
            (Err(_), Some((_, Ok(old)))) => (GUIDE_AGAIN, Ok(old)),
            (Err(why), _) => (
                GUIDE_AGAIN,
                Err(format!("the smithy does not answer: {why}")),
            ),
        };
        *kept = Some((Instant::now() + after, g.clone()));
        g
    }

    /// Queue `order` for `who` at `now`: the job. One at a time per account,
    /// and as many an hour and a day as builds, counted for themselves.
    pub(crate) fn order(&self, who: &Who, order: Order, now: u64) -> Result<String, String> {
        let s = self.shared.get().ok_or(OFF)?;
        if order.recipe.len() > MAX_RECIPE {
            return Err(format!(
                "the recipe is {} bytes, and at most {MAX_RECIPE}",
                order.recipe.len()
            ));
        }
        let mut id = [0u8; 16];
        getrandom::getrandom(&mut id).map_err(|_| "no randomness")?;
        let mut inner = s.inner();
        inner.prune(now);
        let own = |j: &&Job| j.owner == who.uid && j.finished.is_none();
        if inner.jobs.values().find(own).is_some() {
            return Err("a recipe of this account is being forged: wait for it".into());
        }
        inner.started.admits(&who.uid, "forges", now)?;
        if inner.queue.len() >= QUEUE {
            return Err("the smithy's queue is full: try again shortly".into());
        }
        while inner.jobs.len() >= MAX_JOBS {
            if !inner.forget_oldest_done() {
                return Err("the smithy's queue is full: try again shortly".into());
            }
        }
        inner.started.count(who.uid, now);
        inner.jobs.insert(
            id,
            Job {
                owner: who.uid,
                finished: None,
                order: Some(order),
                outcome: None,
            },
        );
        inner.queue.push_back(id);
        drop(inner);
        s.wake.notify_all();
        Ok(vy_manifest::hex(&id))
    }

    /// Where the forging `id` of `who` is, after at most `timeout` of waiting
    /// for it. One that is not `who`'s is there no more than one that never
    /// was.
    pub(crate) fn wait(
        &self,
        who: &Who,
        id: &str,
        timeout: Duration,
        now: u64,
    ) -> Result<Stage, String> {
        let s = self.shared.get().ok_or(OFF)?;
        let key = vy_manifest::from_hex::<16>(id).ok_or(NO_JOB)?;
        let deadline = Instant::now() + timeout;
        let mut inner = s.inner();
        inner.prune(now);
        loop {
            let job = inner.jobs.get(&key).filter(|j| j.owner == who.uid);
            let job = job.ok_or(NO_JOB)?;
            if let Some(o) = &job.outcome {
                return Ok(Stage::Done(Arc::clone(o)));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || s.stop.load(Ordering::SeqCst) {
                return Ok(match inner.queue.iter().position(|q| *q == key) {
                    Some(k) => Stage::Waiting(k),
                    None => Stage::Forging,
                });
            }
            inner = s
                .wake
                .wait_timeout(inner, left)
                .map(|(g, _)| g)
                .unwrap_or_else(|e| e.into_inner().0);
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The site's one line to the smithy: the next recipe, one at a time.
fn dispatch(s: &Shared) {
    loop {
        let (id, owner, order) = {
            let mut inner = s.inner();
            loop {
                if s.stop.load(Ordering::SeqCst) {
                    return;
                }
                let next = inner.queue.pop_front();
                let job = next.and_then(|id| Some((id, inner.jobs.get_mut(&id)?)));
                if let Some((id, job)) = job {
                    if let Some(order) = job.order.take() {
                        break (id, job.owner, order);
                    }
                    continue;
                }
                inner = s.wake.wait(inner).unwrap_or_else(|e| e.into_inner());
            }
        };
        // What the smithy answers is another program's word: if it trips the
        // site over, this forging has failed, and the next one is begun.
        let forged = std::panic::AssertUnwindSafe(|| forge(s, owner, &order));
        let outcome = std::panic::catch_unwind(forged)
            .unwrap_or_else(|_| Outcome::Failed("the smithy's answer does not hold".into()));
        let mut inner = s.inner();
        if let Some(job) = inner.jobs.get_mut(&id) {
            job.outcome = Some(Arc::new(outcome));
            job.finished = Some(now_ms());
        }
        drop(inner);
        s.wake.notify_all();
    }
}

/// `order` to the smithy, and its answer into the page.
fn forge(s: &Shared, owner: [u8; 16], order: &Order) -> Outcome {
    let sketch = order.page.is_none();
    let body = json!({"version": 1, "recept": order.recipe, "prov": sketch});
    let body = serde_json::to_vec(&body).unwrap_or_default();
    let v = match s.ask("POST", "/smid", &body, MAX_ANSWER_BYTES, TIMEOUT) {
        Ok((200, v)) => v,
        Ok((503, _)) => {
            return Outcome::Failed("the smithy has no room now: try again shortly".into())
        }
        Ok((status, _)) => return Outcome::Failed(format!("the smithy answered {status}")),
        Err(why) => return Outcome::Failed(format!("the smithy could not be reached: {why}")),
    };
    match answered(&v, sketch) {
        Err(o) => *o,
        Ok((mut forged, None)) => {
            forged.draft = None;
            Outcome::Forged(forged)
        }
        Ok((mut forged, Some(thing))) => {
            let bytes = thing.files.iter().map(|f| f.bytes.len()).sum();
            let Some(page) = &order.page else {
                return Outcome::Failed("there is no page to put it in".into());
            };
            let all = page.files.all().into_iter();
            let all = all.map(|(p, b)| (p.to_string(), b.to_vec())).collect();
            let kept = add(all, thing).and_then(|d| {
                let request = Request::over(d.files, &serde_json::Map::new(), None)?;
                let whole = request.files.all().into_iter();
                let whole = whole.filter(|(p, _)| p.starts_with("res/"));
                let whole = whole.map(|(_, b)| b.len()).sum();
                Ok(Draft {
                    job: s.drafts.keep(owner, request, now_ms())?,
                    bytes: (bytes, whole),
                    moved: d.moved,
                })
            });
            match kept {
                Ok(d) => {
                    forged.draft = Some(d);
                    Outcome::Forged(forged)
                }
                Err(why) => Outcome::Failed(format!(
                    "it was forged, but the page does not take it: {why}"
                )),
            }
        }
    }
}

/// `text` of the smithy's, at most `most` characters and on one line.
fn line(v: &Value, most: usize) -> String {
    let t = v.as_str().unwrap_or_default().chars();
    t.map(|c| if c.is_control() { ' ' } else { c })
        .take(most)
        .collect()
}

/// The smithy's answer `v`: what was forged, and the thing with its files
/// unless it was a sketch.
fn answered(v: &Value, sketch: bool) -> Result<(Forged, Option<Thing>), Box<Outcome>> {
    let odd = || Box::new(Outcome::Failed("the smithy's answer does not hold".into()));
    if v["version"] != 1 {
        return Err(odd());
    }
    if v["ok"] != true {
        let faults: Vec<Fault> = v["fel"]
            .as_array()
            .ok_or_else(odd)?
            .iter()
            .take(12)
            .map(|f| {
                let say = |k: &str| line(&f[k], 600);
                (f["rad"].as_u64(), say("fel"), say("i stället"))
            })
            .collect();
        return Err(match faults.is_empty() {
            true => odd(),
            false => Box::new(Outcome::Refused(faults)),
        });
    }
    let thing = match sketch {
        true => Thing::sketched(v),
        false => Thing::read(v, true),
    };
    let thing = thing.ok_or_else(odd)?;
    let picture = v["bild"]
        .as_str()
        .filter(|b| b.len() <= MAX_PICTURE / 3 * 4 + 4)
        .and_then(vy_bygg::wire::from_base64)
        .filter(|b| b.starts_with(b"\x89PNG\r\n\x1a\n"))
        .ok_or_else(odd)?;
    let notes = v["obs"].as_array().map(Vec::as_slice).unwrap_or_default();
    let forged = Forged {
        figure: thing.figure,
        name: thing.name.clone(),
        moves: thing.moves.clone(),
        notes: notes.iter().take(12).map(|n| line(n, 400)).collect(),
        seconds: v["sekunder"].as_f64().unwrap_or(0.0),
        picture,
        draft: None,
    };
    Ok((forged, (!sketch).then_some(thing)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bygg::{Bygg, BUILDS_PER_DAY, BUILDS_PER_HOUR};
    use crate::mcp::forged::tests::{a_figure, a_place};

    const KEY: &str = "prov-prov-prov-prov-prov-prov-prov";

    fn who(n: u8) -> Who {
        Who {
            uid: [n; 16],
            name: format!("konto{n}"),
        }
    }

    /// The smithy on, with nothing ever sent to it: what is queued stays so.
    fn quiet() -> (Smedja, Bygg) {
        let b = Bygg::new();
        b.open_for_tests();
        let s = Smedja::new();
        let key = SmedjaKey::new(KEY).unwrap();
        s.open_quiet("http://127.0.0.1:9", key, b.drafts().unwrap())
            .unwrap();
        (s, b)
    }

    fn sketch() -> Order {
        Order {
            recipe: "namn = \"ada\"".into(),
            page: None,
        }
    }

    fn finish_all(s: &Smedja, now: u64) {
        let mut inner = s.shared.get().unwrap().inner();
        inner.queue.clear();
        for j in inner.jobs.values_mut() {
            j.finished = Some(now);
            j.outcome = Some(Arc::new(Outcome::Failed("prov".into())));
        }
    }

    /// A smithy that does not answer is asked for its guide once in a while,
    /// and not by everybody who wants it: nobody else waits.
    #[test]
    fn a_silent_smithy_is_not_asked_by_everybody() {
        let (s, _b) = quiet();
        let why = s.guide().unwrap_err();
        assert!(why.contains("does not answer"), "{why}");
        let begun = Instant::now();
        assert_eq!(s.guide().unwrap_err(), why);
        assert!(begun.elapsed() < Duration::from_millis(50));
        let guide = &s.shared.get().unwrap().guide;
        // One that has been fetched before is better than none.
        let old = Arc::new(json!({"delar": [], "recept": []}));
        *guide.lock().unwrap() = Some((Instant::now(), Ok(Arc::clone(&old))));
        assert_eq!(s.guide().unwrap(), old);
    }

    /// The threat analysis, test 2: one at a time per account, as many an hour
    /// and a day as builds, so many waiting of all accounts, and no long
    /// recipe.
    #[test]
    fn the_limits_of_forging() {
        let (s, _b) = quiet();
        let t0 = 1_000_000_000u64;
        let one = who(1);
        s.order(&one, sketch(), t0).unwrap();
        let again = s.order(&one, sketch(), t0).unwrap_err();
        assert!(again.contains("is being forged"), "{again}");
        let long = Order {
            recipe: "#".repeat(MAX_RECIPE + 1),
            page: None,
        };
        assert!(s.order(&who(2), long, t0).unwrap_err().contains("at most"));
        for _ in 1..BUILDS_PER_HOUR {
            finish_all(&s, t0);
            s.order(&one, sketch(), t0).unwrap();
        }
        finish_all(&s, t0);
        let no = s.order(&one, sketch(), t0 + 1).unwrap_err();
        assert!(no.contains("forges at most 20 times an hour"), "{no}");
        let mut t = t0;
        for _ in 1..BUILDS_PER_DAY / BUILDS_PER_HOUR {
            t += 3_600_000;
            for _ in 0..BUILDS_PER_HOUR {
                finish_all(&s, t);
                s.order(&one, sketch(), t).unwrap();
            }
        }
        finish_all(&s, t);
        let no = s.order(&one, sketch(), t + 3_600_000).unwrap_err();
        assert!(no.contains("100 times a day"), "{no}");

        let (s, _b) = quiet();
        for n in 0..QUEUE as u8 {
            s.order(&who(n + 1), sketch(), t0).unwrap();
        }
        let full = s.order(&who(99), sketch(), t0).unwrap_err();
        assert!(full.contains("queue is full"), "{full}");
    }

    /// The threat analysis, test 3: a forging is its account's, and is
    /// forgotten after half an hour.
    #[test]
    fn a_forging_is_its_accounts_and_is_forgotten() {
        let (s, _b) = quiet();
        let t0 = 1_000_000_000u64;
        s.order(&who(1), sketch(), t0).unwrap();
        let id = s.order(&who(2), sketch(), t0).unwrap();
        let wait = |n: u8, id: &str, t| s.wait(&who(n), id, Duration::ZERO, t);
        assert!(matches!(wait(2, &id, t0), Ok(Stage::Waiting(1))));
        for (n, id) in [(1, id.as_str()), (2, &"0".repeat(32)), (2, "x")] {
            assert_eq!(wait(n, id, t0).err().unwrap(), NO_JOB);
        }
        finish_all(&s, t0);
        assert!(matches!(wait(2, &id, t0), Ok(Stage::Done(_))));
        assert!(wait(2, &id, t0 + KEEP_MS).is_err());
    }

    /// Without an address and a key there is no smithy; only plain HTTP
    /// reaches one; and the key is never written.
    #[test]
    fn the_smithy_is_off_without_an_address_and_a_key() {
        let s = Smedja::new();
        assert!(!s.on());
        assert_eq!(s.order(&who(1), sketch(), 0).unwrap_err(), OFF);
        assert!(s.guide().is_err());
        // One that does not answer: the address is not told to the assistant.
        let (quiet, _b) = quiet();
        let why = quiet.guide().unwrap_err();
        assert!(!why.contains("127.0.0.1"), "{why}");
        let b = Bygg::new();
        b.open_for_tests();
        for bad in ["https://x", "x:1", "http://", "http://a/b", "http://u:p@a"] {
            let key = SmedjaKey::new(KEY).unwrap();
            let why = s.open(bad, key, b.drafts().unwrap()).unwrap_err();
            assert!(bad == "http://" || !why.contains(bad), "{why}");
        }
        for bad in ["", "kort", &"a".repeat(257), &format!("{KEY} x")] {
            assert!(SmedjaKey::new(bad).is_none(), "{bad}");
        }
        let key = SmedjaKey::new(KEY).unwrap();
        assert!(!format!("{key:?}").contains("prov"));
    }

    /// The threat analysis, test 4: an answer that does not hold is none.
    #[test]
    fn an_answer_is_tried_before_it_is_used() {
        let picture = vy_bygg::wire::base64(b"\x89PNG\r\n\x1a\nprov");
        let whole = |mut v: Value| {
            v["bild"] = picture.clone().into();
            v
        };
        let fine = |v: &Value, sketch| answered(v, sketch).ok().unwrap();
        let (f, thing) = fine(&whole(a_figure("ada", true)), false);
        assert!(f.figure && f.moves.len() == 2 && thing.unwrap().files.len() == 9);
        let (f, thing) = fine(&whole(a_place()), false);
        assert!(!f.figure && f.name == "Hällmarken" && thing.is_some());
        // A sketch has a picture, and no files or movements.
        let mut v = whole(a_figure("ada", true));
        (v["filer"], v["rorelser"]) = (json!([]), json!([]));
        assert!(fine(&v, true).1.is_none());
        assert!(answered(&v, false).is_err());

        let odd = |v: Value| match answered(&v, false) {
            Err(o) => assert!(matches!(*o, Outcome::Failed(_)), "{v}"),
            Ok(_) => panic!("{v}"),
        };
        odd(json!([]));
        odd(a_figure("ada", true));
        odd(json!({"version": 1, "ok": false}));
        odd(json!({"version": 1, "ok": false, "fel": []}));
        let mut v = whole(a_figure("ada", true));
        v["version"] = 2.into();
        odd(v);
        let mut v = whole(a_figure("ada", true));
        v["bild"] = vy_bygg::wire::base64(b"<html>").into();
        odd(v);
        // What is wrong with a recipe is said on one line, and not without end.
        let v = json!({"version": 1, "ok": false, "fel": [
            {"rad": 3, "fel": "a\nb", "i stället": "c".repeat(9000)}, {"fel": "d"},
        ]});
        let Err(o) = answered(&v, false) else {
            panic!("it does not hold");
        };
        let Outcome::Refused(f) = *o else {
            panic!("it is the recipe that is wrong");
        };
        assert_eq!(
            (f[0].0, f[0].1.as_str(), f[0].2.len()),
            (Some(3), "a b", 600)
        );
        assert_eq!(f[1], (None, "d".into(), String::new()));
    }
}
