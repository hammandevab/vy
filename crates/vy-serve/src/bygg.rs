//! Builds on the site (`docs/bygg/README.md`, steg 2): a page's files are
//! built by the build service (`vy-bygg`, `VY_BYGG_URL`), which the site
//! alone reaches, over a private network. The site holds everything else:
//! who may build, the queue, the limits, the results, and publishing a
//! built page (`sidor.rs`), signed with the account's managed key.
//!
//! Under [`BYGG_PREFIX`], each with the account's publishing key as
//! `Authorization: Bearer vypk_…` but the first:
//!
//! | | |
//! | --- | --- |
//! | `GET /_vy/bygg/` | whether builds are on and the service answers |
//! | `POST /_vy/bygg/build` | a page's files ([`vy_bygg::wire::Request`]): `202` and the job |
//! | `GET /_vy/bygg/job/<id>` | the job: queued, building, failed or built, with the log and the checks |
//! | `GET /_vy/bygg/job/<id>/module.wasm` | the module |
//! | `GET /_vy/bygg/job/<id>/preview.png` | the picture |
//! | `POST /_vy/bygg/job/<id>/publish` | `{"page": "<name>"}`: published, its `vy://` address |
//!
//! Everything here is done for an account ([`Who`]), whatever proved who it
//! is: a publishing key here, and an assistant's token at the connector
//! (`mcp.rs`, steg 3), which calls [`Bygg::take_turn`],
//! [`Bygg::queue_turn`], [`Bygg::look`] and the rest with the account its
//! token stands for. A job is its account's and no one else's: another
//! account is told there is none.
//!
//! Nothing of a body or a key is logged.

use crate::sidor::Who;
use crate::Reply;
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use vy_bygg::wire::{Built, Request};

/// Where builds begin.
pub const BYGG_PREFIX: &str = "/_vy/bygg/";
/// The most builds of an account in an hour, and in a day.
pub const BUILDS_PER_HOUR: usize = 20;
/// See [`BUILDS_PER_HOUR`].
pub const BUILDS_PER_DAY: usize = 100;
/// The most builds waiting, of all accounts.
pub const QUEUE: usize = 16;
/// How long a build's result is kept after it is done.
pub const KEEP_MS: u64 = 30 * 60 * 1000;
/// The most jobs kept, and the most bytes of their files and results.
pub const MAX_JOBS: usize = 64;
/// See [`MAX_JOBS`].
pub const MAX_BYTES: usize = 192 * 1024 * 1024;
/// The most builds whose files are read at once.
pub const READERS_AT_ONCE: usize = 4;
/// How long a build's files may take to arrive, and wait for each part.
pub const BODY_DEADLINE_MS: u64 = 120_000;
/// See [`BODY_DEADLINE_MS`].
pub const BODY_READ_TIMEOUT_MS: u64 = 30_000;
/// The most drafts of an account ([`Drafts`]): one more, and its oldest is
/// forgotten.
pub const DRAFTS: usize = 4;
/// How long the build service may take to answer: its own limits (180 s
/// for cargo, 90 s for the check) and some.
pub const SERVICE_TIMEOUT: Duration = Duration::from_secs(300);
/// How often the site asks the service whether it builds.
const HEALTH_EVERY: Duration = Duration::from_secs(30);

fn text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

fn json_reply(status: u16, v: serde_json::Value) -> Reply {
    Reply::new(
        status,
        serde_json::to_vec(&v).unwrap_or_default(),
        "application/json",
    )
    .header("Cache-Control", "no-store")
}

/// How often each account has begun something: at most
/// [`BUILDS_PER_HOUR`] and [`BUILDS_PER_DAY`]. The builds have one, and the
/// smithy (`smedja.rs`) one of its own.
#[derive(Default)]
pub(crate) struct Meter(HashMap<[u8; 16], VecDeque<u64>>);

impl Meter {
    /// Forget what is older than a day.
    pub(crate) fn prune(&mut self, now: u64) {
        for times in self.0.values_mut() {
            while times.front().is_some_and(|&t| t + 24 * 3_600_000 <= now) {
                times.pop_front();
            }
        }
        self.0.retain(|_, t| !t.is_empty());
    }

    /// Whether `uid` may begin one more at `now`, or how many times an
    /// account `does` it at most.
    pub(crate) fn admits(&self, uid: &[u8; 16], does: &str, now: u64) -> Result<(), String> {
        let times = self.0.get(uid);
        let last_hour = times.map_or(0, |t| t.iter().filter(|&&t| t + 3_600_000 > now).count());
        if last_hour >= BUILDS_PER_HOUR {
            return Err(format!(
                "an account {does} at most {BUILDS_PER_HOUR} times an hour"
            ));
        }
        if times.map_or(0, VecDeque::len) >= BUILDS_PER_DAY {
            return Err(format!(
                "an account {does} at most {BUILDS_PER_DAY} times a day"
            ));
        }
        Ok(())
    }

    /// `uid` began one at `now`.
    pub(crate) fn count(&mut self, uid: [u8; 16], now: u64) {
        self.0.entry(uid).or_default().push_back(now);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Queued,
    Building,
    Failed,
    Built,
    /// Files to build on, which nobody has built ([`Drafts`]).
    Draft,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Queued => "queued",
            State::Building => "building",
            State::Failed => "failed",
            State::Built => "built",
            State::Draft => "draft",
        }
    }
}

struct Job {
    owner: [u8; 16],
    finished: Option<u64>,
    state: State,
    request: Arc<Request>,
    built: Option<Arc<Built>>,
}

impl Job {
    fn bytes(&self) -> usize {
        self.request.files.size()
            + self.built.as_ref().map_or(0, |b| {
                b.log.len()
                    + b.module.as_ref().map_or(0, Vec::len)
                    + b.preview.as_ref().map_or(0, Vec::len)
            })
    }

    fn done(&self) -> bool {
        matches!(self.state, State::Built | State::Failed | State::Draft)
    }
}

#[derive(Default)]
struct Inner {
    jobs: HashMap<[u8; 16], Job>,
    queue: VecDeque<[u8; 16]>,
    /// When each account's builds were tried, for the limits.
    started: Meter,
    /// The accounts whose files are on their way ([`Turn`]).
    sending: HashSet<[u8; 16]>,
    /// What the service said when it was last asked.
    health: Option<Result<String, String>>,
}

impl Inner {
    fn bytes(&self) -> usize {
        self.jobs.values().map(Job::bytes).sum()
    }

    /// Forget what was done longer ago than [`KEEP_MS`].
    fn prune(&mut self, now: u64) {
        self.jobs
            .retain(|_, j| j.finished.is_none_or(|t| t + KEEP_MS > now));
        self.started.prune(now);
    }

    /// Forget the job done first, of whoever it was.
    fn forget_oldest_done(&mut self) -> bool {
        let oldest = self
            .jobs
            .iter()
            .filter(|(_, j)| j.done())
            .min_by_key(|(_, j)| j.finished)
            .map(|(id, _)| *id);
        oldest.is_some_and(|id| self.jobs.remove(&id).is_some())
    }
}

struct Shared {
    url: String,
    inner: Mutex<Inner>,
    wake: Condvar,
    stop: AtomicBool,
}

impl Shared {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A job as [`Bygg::look`] sees it.
pub(crate) struct Look {
    /// `queued`, `building`, `failed`, `built` or `draft`.
    pub(crate) state: &'static str,
    /// How many wait before it, while it is queued.
    pub(crate) queue: usize,
    /// Its files and how its picture is drawn.
    pub(crate) request: Arc<Request>,
    /// What came of it, once it is done.
    pub(crate) built: Option<Arc<Built>>,
}

/// The site's builds, when it has a build service.
pub(crate) struct Bygg {
    shared: OnceLock<Arc<Shared>>,
    readers: AtomicUsize,
}

/// An account's turn to send a build's files ([`Bygg::take_turn`]): held
/// until the build is queued or refused, and given back when it is
/// dropped.
pub(crate) struct Turn {
    shared: Arc<Shared>,
    uid: [u8; 16],
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.shared.inner().sending.remove(&self.uid);
    }
}

/// One of the builds whose files are read at once
/// ([`Bygg::reader_begins`]), given back when it is dropped.
pub(crate) struct Reader<'a>(&'a Bygg);

impl Drop for Reader<'_> {
    fn drop(&mut self) {
        self.0.readers.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Drop for Bygg {
    fn drop(&mut self) {
        if let Some(s) = self.shared.get() {
            s.stop.store(true, Ordering::SeqCst);
            s.wake.notify_all();
        }
    }
}

fn hex_id(id: &[u8; 16]) -> String {
    vy_manifest::hex(id)
}

impl Bygg {
    pub(crate) fn new() -> Bygg {
        Bygg {
            shared: OnceLock::new(),
            readers: AtomicUsize::new(0),
        }
    }

    /// Build with the service at `url` (`http://<host>[:<port>]`), one
    /// build at a time, on a thread of its own.
    pub(crate) fn open(&self, url: &str) -> Result<(), String> {
        let shared = self.open_quiet(url)?;
        std::thread::spawn(move || dispatch(shared));
        Ok(())
    }

    /// Builds on, with nothing sent to the service yet: what [`Bygg::open`]
    /// does before it starts sending, and for the tests all there is.
    fn open_quiet(&self, url: &str) -> Result<Arc<Shared>, String> {
        let url = url.trim().trim_end_matches('/').to_string();
        if !url
            .strip_prefix("http://")
            .is_some_and(|h| !h.is_empty() && !h.contains(['/', '?', '#', '@']))
        {
            return Err(format!(
                "{url:?} is not http://<host>[:<port>]: the build service is reached over the private network"
            ));
        }
        let shared = Arc::new(Shared {
            url,
            inner: Mutex::new(Inner::default()),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
        });
        if self.shared.set(Arc::clone(&shared)).is_err() {
            return Err("builds are on already".into());
        }
        Ok(shared)
    }

    /// Builds on with nothing ever sent to a service, for the tests: jobs
    /// are queued and stay so.
    #[cfg(test)]
    pub(crate) fn open_for_tests(&self) {
        let _ = self.open_quiet("http://127.0.0.1:9");
    }

    /// Where drafts are kept, when builds are on.
    pub(crate) fn drafts(&self) -> Option<Drafts> {
        self.shared.get().map(|s| Drafts(Arc::clone(s)))
    }

    /// Whether builds are on.
    pub(crate) fn on(&self) -> bool {
        self.shared.get().is_some()
    }

    /// One of the [`READERS_AT_ONCE`] builds whose files are read at once.
    pub(crate) fn reader_begins(&self) -> Option<Reader<'_>> {
        let r = Reader(self);
        (self.readers.fetch_add(1, Ordering::SeqCst) < READERS_AT_ONCE).then_some(r)
    }

    /// Whether the build service said it builds when it was last asked.
    pub(crate) fn is_ready(&self) -> bool {
        self.shared
            .get()
            .is_some_and(|s| matches!(s.inner().health, Some(Ok(_))))
    }

    /// `GET /_vy/bygg/`: on, and what the service said when last asked.
    pub(crate) fn about(&self) -> Reply {
        let Some(s) = self.shared.get() else {
            return text(404, "not found");
        };
        let inner = s.inner();
        let service = match &inner.health {
            None => json!({"ready": false, "said": "not asked yet"}),
            Some(Ok(sdk)) => json!({"ready": true, "sdk": sdk}),
            Some(Err(why)) => json!({"ready": false, "said": why}),
        };
        json_reply(
            200,
            json!({"on": true, "service": service, "queue": inner.queue.len()}),
        )
    }

    /// `who`'s turn to send a build of about `length` bytes at `now`, tried
    /// before the files are read: one build at a time per account, queued,
    /// building or with its files on the way, so that one account holds at
    /// most one of the [`READERS_AT_ONCE`] (granskning 0149, fynd 5);
    /// [`BUILDS_PER_HOUR`] and [`BUILDS_PER_DAY`], each turn counted as a
    /// build whatever becomes of it; room in the queue and in memory.
    pub(crate) fn take_turn(&self, who: &Who, length: usize, now: u64) -> Result<Turn, Reply> {
        let Some(s) = self.shared.get() else {
            return Err(text(404, "not found"));
        };
        let mut inner = s.inner();
        Self::admit_in(&mut inner, who, length, now)?;
        inner.sending.insert(who.uid);
        inner.started.count(who.uid, now);
        Ok(Turn {
            shared: Arc::clone(s),
            uid: who.uid,
        })
    }

    fn admit_in(inner: &mut Inner, who: &Who, length: usize, now: u64) -> Result<(), Reply> {
        inner.prune(now);
        if inner.sending.contains(&who.uid) {
            return Err(text(
                429,
                "the files of a build of this account are on their way: wait for them",
            ));
        }
        if inner.jobs.values().any(|j| j.owner == who.uid && !j.done()) {
            return Err(text(
                429,
                "a build of this account is under way: wait for it",
            ));
        }
        inner
            .started
            .admits(&who.uid, "builds", now)
            .map_err(|why| text(429, &why))?;
        Self::room_in(inner, length)
    }

    /// Room in the queue and in memory for files of `length` bytes.
    fn room_in(inner: &mut Inner, length: usize) -> Result<(), Reply> {
        if inner.queue.len() >= QUEUE {
            return Err(text(503, "the build queue is full: try again shortly"));
        }
        inner.make_room(length)
    }
}

impl Inner {
    /// Room in memory for one more job with files of `length` bytes.
    fn make_room(&mut self, length: usize) -> Result<(), Reply> {
        while self.jobs.len() >= MAX_JOBS || self.bytes() + length > MAX_BYTES {
            if !self.forget_oldest_done() {
                return Err(text(
                    503,
                    "the site holds as many builds as it may: try again shortly",
                ));
            }
        }
        Ok(())
    }
}

/// Where the files are kept that something else than a build made: the
/// smithy's ([`crate::smedja`]).
pub(crate) struct Drafts(Arc<Shared>);

impl Drafts {
    /// Keep `request` for `uid` as a job nobody has built, for as long as a
    /// build: its id, to build `from`.
    pub(crate) fn keep(&self, uid: [u8; 16], request: Request, now: u64) -> Result<String, String> {
        let mut id = [0u8; 16];
        getrandom::getrandom(&mut id).map_err(|_| "no randomness")?;
        let mut inner = self.0.inner();
        inner.prune(now);
        let mut own: Vec<_> = inner
            .jobs
            .iter()
            .filter(|(_, j)| j.owner == uid && j.state == State::Draft)
            .map(|(id, j)| (j.finished, *id))
            .collect();
        own.sort_unstable();
        for (_, old) in own.iter().rev().skip(DRAFTS - 1) {
            inner.jobs.remove(old);
        }
        inner
            .make_room(request.files.size())
            .map_err(|r| String::from_utf8_lossy(&r.body).trim().to_string())?;
        inner.jobs.insert(
            id,
            Job {
                owner: uid,
                finished: Some(now),
                state: State::Draft,
                request: Arc::new(request),
                built: None,
            },
        );
        Ok(hex_id(&id))
    }
}

impl Bygg {
    /// Queue `request` with the account's `turn`: `202` with the job and
    /// how many wait before it. The turn ends here, whatever the answer.
    pub(crate) fn submit_turn(&self, turn: Turn, request: Request) -> Reply {
        match self.queue_turn(turn, request) {
            Ok((id, ahead)) => json_reply(202, json!({"job": id, "queue": ahead})),
            Err(no) => no,
        }
    }

    /// Queue `request` with the account's `turn`: the job's id and how
    /// many wait before it, or why not. The turn ends here, whatever the
    /// answer.
    pub(crate) fn queue_turn(
        &self,
        turn: Turn,
        request: Request,
    ) -> Result<(String, usize), Reply> {
        let Some(s) = self.shared.get() else {
            return Err(text(404, "not found"));
        };
        let mut id = [0u8; 16];
        if getrandom::getrandom(&mut id).is_err() {
            return Err(text(503, "no randomness"));
        }
        let queued = {
            let mut inner = s.inner();
            Self::room_in(&mut inner, request.files.size()).map(|()| {
                let ahead = inner.queue.len();
                inner.jobs.insert(
                    id,
                    Job {
                        owner: turn.uid,
                        finished: None,
                        state: State::Queued,
                        request: Arc::new(request),
                        built: None,
                    },
                );
                inner.queue.push_back(id);
                (hex_id(&id), ahead)
            })
        };
        // Taken after the lock above is let go: ending the turn takes it.
        drop(turn);
        s.wake.notify_all();
        queued
    }

    /// Queue `request` for `who` at `now`: a turn taken and used at once.
    #[cfg(test)]
    pub(crate) fn submit(&self, who: &Who, request: Request, now: u64) -> Reply {
        match self.take_turn(who, request.files.size(), now) {
            Ok(turn) => self.submit_turn(turn, request),
            Err(no) => no,
        }
    }

    /// Wait until the job `id` of `who` is done, at most `timeout`:
    /// whether it is. A job that is not `who`'s is never done.
    pub(crate) fn wait(&self, who: &Who, id: &str, timeout: Duration) -> bool {
        let Some(s) = self.shared.get() else {
            return false;
        };
        let Some(key) = vy_manifest::from_hex::<16>(id) else {
            return false;
        };
        let deadline = Instant::now() + timeout;
        let mut inner = s.inner();
        loop {
            match inner.jobs.get(&key) {
                Some(j) if j.owner == who.uid => {
                    if j.done() {
                        return true;
                    }
                }
                _ => return false,
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || s.stop.load(Ordering::SeqCst) {
                return false;
            }
            inner = s
                .wake
                .wait_timeout(inner, left)
                .map(|(g, _)| g)
                .unwrap_or_else(|e| e.into_inner().0);
        }
    }

    /// Where the job `id` of `who` is, with its files and what came of it
    /// once it is done; 404 for another's or none.
    pub(crate) fn look(&self, who: &Who, id: &str, now: u64) -> Result<Look, Reply> {
        self.with_job(who, id, now, |job, inner| {
            let key = vy_manifest::from_hex::<16>(id).unwrap_or_default();
            Ok(Look {
                state: job.state.name(),
                queue: inner.queue.iter().position(|q| *q == key).unwrap_or(0),
                request: Arc::clone(&job.request),
                built: job.built.clone(),
            })
        })
    }

    /// The job `id` of `who`, in `f`; 404 for another's or none.
    fn with_job<T>(
        &self,
        who: &Who,
        id: &str,
        now: u64,
        f: impl FnOnce(&Job, &Inner) -> Result<T, Reply>,
    ) -> Result<T, Reply> {
        let Some(s) = self.shared.get() else {
            return Err(text(404, "not found"));
        };
        let none = || text(404, "no such job");
        let id = vy_manifest::from_hex::<16>(id).ok_or_else(none)?;
        let mut inner = s.inner();
        inner.prune(now);
        let inner = &*inner;
        match inner.jobs.get(&id) {
            Some(j) if j.owner == who.uid => f(j, inner),
            _ => Err(none()),
        }
    }

    /// `GET job/<id>`: where the job is, and when it is done what came of
    /// it.
    pub(crate) fn status(&self, who: &Who, id: &str, now: u64) -> Reply {
        self.with_job(who, id, now, |job, inner| {
            let mut v = json!({"job": id, "state": job.state.name()});
            if job.state == State::Queued {
                let key = vy_manifest::from_hex::<16>(id).unwrap_or_default();
                v["queue"] = inner
                    .queue
                    .iter()
                    .position(|q| *q == key)
                    .unwrap_or(0)
                    .into();
            }
            if let Some(b) = &job.built {
                v["sdk"] = b.sdk.clone().into();
                v["log"] = b.log.clone().into();
                v["abi"] = b.abi.clone().into();
                v["frames"] = b.frames.clone().into();
                v["seconds"] = b.seconds.into();
                v["size"] = b.module.as_ref().map_or(0, Vec::len).into();
                v["module"] = b
                    .module
                    .as_deref()
                    .map(|m| vy_manifest::Hash::of(m).hex())
                    .into();
                v["preview"] = b.preview.is_some().into();
            }
            Ok(json_reply(200, v))
        })
        .unwrap_or_else(|r| r)
    }

    /// `GET job/<id>/module.wasm` and `GET job/<id>/preview.png`.
    pub(crate) fn file(&self, who: &Who, id: &str, which: &str, now: u64) -> Reply {
        self.with_job(who, id, now, |job, _| {
            let b = job
                .built
                .as_ref()
                .ok_or_else(|| text(404, "the job is not done"))?;
            let (bytes, mime) = match which {
                "module.wasm" => (b.module.as_ref(), "application/wasm"),
                "preview.png" => (b.preview.as_ref(), "image/png"),
                _ => return Err(text(404, "not found")),
            };
            let bytes = bytes.ok_or_else(|| text(404, "the build made none"))?;
            Ok(Reply::new(200, bytes.clone(), mime).header("Cache-Control", "no-store"))
        })
        .unwrap_or_else(|r| r)
    }

    /// The request and the module of `who`'s job `id`, when it was built
    /// and holds: what publishing it takes.
    pub(crate) fn built(
        &self,
        who: &Who,
        id: &str,
        now: u64,
    ) -> Result<(Arc<Request>, Vec<u8>), Reply> {
        self.with_job(who, id, now, |job, _| match (&job.built, job.state) {
            (Some(b), State::Built) if b.ok => match &b.module {
                Some(m) => Ok((Arc::clone(&job.request), m.clone())),
                None => Err(text(409, "the build made no module")),
            },
            (Some(_), _) => Err(text(
                409,
                "the build did not hold (see its log and checks): it cannot be published",
            )),
            (None, State::Draft) => Err(text(
                409,
                "the job is a draft: vy_build from it, look at the picture, and publish that",
            )),
            (None, _) => Err(text(409, "the job is not built yet")),
        })
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The site's one line to the service: the next job, one at a time, and
/// now and then whether the service builds.
fn dispatch(shared: Arc<Shared>) {
    let mut asked: Option<Instant> = None;
    loop {
        let next = {
            let mut inner = shared.inner();
            loop {
                if shared.stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(id) = inner.queue.pop_front() {
                    if let Some(job) = inner.jobs.get_mut(&id) {
                        job.state = State::Building;
                        break Some((id, Arc::clone(&job.request)));
                    }
                    continue;
                }
                let due =
                    asked.map_or(Duration::ZERO, |t| HEALTH_EVERY.saturating_sub(t.elapsed()));
                if due.is_zero() {
                    break None;
                }
                inner = shared
                    .wake
                    .wait_timeout(inner, due)
                    .map(|(g, _)| g)
                    .unwrap_or_else(|e| e.into_inner().0);
            }
        };
        let Some((id, request)) = next else {
            let said = vy_bygg::wire::http(
                "GET",
                &shared.url,
                "/health",
                &[],
                b"",
                64 * 1024,
                Duration::from_secs(5),
            )
            .and_then(|(status, body)| {
                let v: serde_json::Value =
                    serde_json::from_slice(&body).map_err(|_| format!("it answered {status}"))?;
                if v["ready"] == true {
                    Ok(v["sdk"].as_str().unwrap_or_default().to_string())
                } else {
                    Err(format!(
                        "it does not build: {}",
                        v["why"].as_str().unwrap_or("it did not say why")
                    ))
                }
            });
            shared.inner().health = Some(said);
            asked = Some(Instant::now());
            continue;
        };
        let failed = |why: String| Built {
            log: format!("error: {why}\n"),
            ..Built::default()
        };
        let built = match vy_bygg::wire::http(
            "POST",
            &shared.url,
            "/build",
            &[],
            &request.to_json(),
            vy_bygg::wire::MAX_ANSWER_BYTES,
            SERVICE_TIMEOUT,
        ) {
            Ok((200, body)) => Built::from_json(&body).unwrap_or_else(failed),
            Ok((status, body)) => {
                let why = serde_json::from_slice::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v["error"].as_str().map(str::to_string))
                    .unwrap_or_default();
                failed(format!("the build service answered {status}: {why}"))
            }
            Err(e) => failed(format!("the build service could not be reached: {e}")),
        };
        let mut inner = shared.inner();
        if let Some(job) = inner.jobs.get_mut(&id) {
            job.state = if built.ok {
                State::Built
            } else {
                State::Failed
            };
            job.built = Some(Arc::new(built));
            job.finished = Some(now_ms());
        }
        drop(inner);
        shared.wake.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(n: u8) -> Who {
        Who {
            uid: [n; 16],
            name: format!("konto{n}"),
        }
    }

    fn request() -> Request {
        vy_bygg::hello()
    }

    /// Builds on, with nothing sent to a service: the jobs stay queued,
    /// and the limits are what is tried.
    fn quiet() -> Bygg {
        let b = Bygg::new();
        b.open_quiet("http://127.0.0.1:9").unwrap();
        b
    }

    fn status(r: &Reply) -> u16 {
        r.status
    }

    /// The threat analysis, test 6: one build at a time per account, at most
    /// 20 an hour and 100 a day, and at most 16 waiting of all accounts.
    #[test]
    fn the_limits_of_builds() {
        let b = quiet();
        let t0 = 1_000_000_000u64;
        let one = who(1);
        assert_eq!(status(&b.submit(&one, request(), t0)), 202);
        let again = b.submit(&one, request(), t0);
        assert_eq!(status(&again), 429);
        assert!(String::from_utf8_lossy(&again.body).contains("under way"));
        // The account's hour, with its earlier builds done.
        let shared = b.shared.get().unwrap();
        let finish_all = || {
            let mut inner = shared.inner();
            inner.queue.clear();
            for j in inner.jobs.values_mut() {
                j.state = State::Failed;
                j.finished = Some(t0);
            }
        };
        for _ in 1..BUILDS_PER_HOUR {
            finish_all();
            assert_eq!(status(&b.submit(&one, request(), t0)), 202);
        }
        finish_all();
        let r = b.submit(&one, request(), t0 + 1000);
        assert_eq!(status(&r), 429);
        assert!(String::from_utf8_lossy(&r.body).contains("20 times an hour"));
        // An hour on, it may again; a day holds 100.
        let mut t = t0 + 3_600_000;
        let mut made = BUILDS_PER_HOUR;
        while made < BUILDS_PER_DAY {
            finish_all();
            let r = b.submit(&one, request(), t);
            if status(&r) == 429 {
                t += 3_600_000;
                continue;
            }
            assert_eq!(status(&r), 202);
            made += 1;
        }
        finish_all();
        t += 3_600_000;
        let r = b.submit(&one, request(), t);
        assert!(
            String::from_utf8_lossy(&r.body).contains("100 times a day"),
            "{}",
            String::from_utf8_lossy(&r.body)
        );

        // Sixteen waiting, of sixteen accounts; the seventeenth is told to
        // come back.
        let b = quiet();
        for n in 0..QUEUE as u8 {
            assert_eq!(status(&b.submit(&who(n + 10), request(), t0)), 202, "{n}");
        }
        let full = b.submit(&who(200), request(), t0);
        assert_eq!(status(&full), 503);
        assert!(String::from_utf8_lossy(&full.body).contains("queue is full"));
    }

    /// Granskning 0149, fynd 5: an account has one turn to send files at a
    /// time, so it holds at most one of the readers; a turn is counted as
    /// a build whatever becomes of it.
    #[test]
    fn one_turn_at_a_time_and_every_turn_counts() {
        let b = quiet();
        let t0 = 1_000_000_000u64;
        let one = who(1);
        let turn = b.take_turn(&one, 1000, t0).unwrap();
        let again = b.take_turn(&one, 1000, t0).err().unwrap();
        assert_eq!(status(&again), 429);
        assert!(String::from_utf8_lossy(&again.body).contains("on their way"));
        // Another account is not held up by it.
        drop(b.take_turn(&who(2), 1000, t0).unwrap());
        // Files that never came: the turn ends, and it counted.
        drop(turn);
        for _ in 1..BUILDS_PER_HOUR {
            drop(b.take_turn(&one, 1000, t0).unwrap());
        }
        let r = b.take_turn(&one, 1000, t0).err().unwrap();
        assert!(String::from_utf8_lossy(&r.body).contains("20 times an hour"));
    }

    /// The threat analysis, test 6: a job is its account's: another
    /// account, and a guess, are told there is none; done, it is kept 30
    /// minutes and then forgotten.
    #[test]
    fn a_job_is_its_accounts_and_is_forgotten() {
        let b = quiet();
        let t0 = 1_000_000_000u64;
        let r = b.submit(&who(1), request(), t0);
        let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        let id = v["job"].as_str().unwrap().to_string();
        assert_eq!(id.len(), 32);
        assert_eq!(status(&b.status(&who(1), &id, t0)), 200);
        assert_eq!(status(&b.status(&who(2), &id, t0)), 404);
        assert_eq!(status(&b.file(&who(2), &id, "module.wasm", t0)), 404);
        assert!(b.built(&who(2), &id, t0).is_err());
        assert_eq!(status(&b.status(&who(1), &"0".repeat(32), t0)), 404);
        assert_eq!(status(&b.status(&who(1), "x", t0)), 404);
        {
            let mut inner = b.shared.get().unwrap().inner();
            inner.queue.clear();
            let j = inner.jobs.values_mut().next().unwrap();
            j.state = State::Failed;
            j.finished = Some(t0);
        }
        assert_eq!(status(&b.status(&who(1), &id, t0 + KEEP_MS - 1)), 200);
        assert_eq!(status(&b.status(&who(1), &id, t0 + KEEP_MS)), 404);
    }

    /// What the smithy made is kept as a job nobody has built: its
    /// account's, to build from and to read, never to publish, and an
    /// account has few of them.
    #[test]
    fn a_draft_is_kept_and_never_published() {
        let b = quiet();
        let t0 = 1_000_000_000u64;
        let drafts = b.drafts().unwrap();
        let id = drafts.keep([1; 16], request(), t0).unwrap();
        let look = b.look(&who(1), &id, t0).ok().unwrap();
        assert_eq!((look.state, look.built.is_none()), ("draft", true));
        assert!(b.look(&who(2), &id, t0).is_err());
        let no = b.built(&who(1), &id, t0).err().unwrap();
        assert_eq!(status(&no), 409);
        assert!(String::from_utf8_lossy(&no.body).contains("a draft"));
        assert!(b.wait(&who(1), &id, Duration::ZERO));
        // It is no build under way, and counts as none.
        assert_eq!(status(&b.submit(&who(1), request(), t0)), 202);
        // Another account's stays, whatever this one does.
        let theirs = drafts.keep([2; 16], request(), t0).unwrap();
        for k in 1..=DRAFTS as u64 {
            drafts.keep([1; 16], request(), t0 + k).unwrap();
        }
        assert!(b.look(&who(1), &id, t0 + 9).is_err());
        assert!(b.look(&who(2), &theirs, t0 + 9).is_ok());
        assert!(b.look(&who(2), &theirs, t0 + KEEP_MS).is_err());
    }

    /// Builds are off without a service, and only plain HTTP reaches one.
    #[test]
    fn off_without_a_service() {
        let b = Bygg::new();
        assert!(!b.on());
        assert_eq!(status(&b.about()), 404);
        assert_eq!(status(&b.submit(&who(1), request(), 0)), 404);
        for bad in [
            "https://vy-bygg.railway.internal",
            "vy-bygg:8080",
            "http://",
            "http://a/b",
        ] {
            assert!(Bygg::new().open(bad).is_err(), "{bad}");
        }
    }
}
