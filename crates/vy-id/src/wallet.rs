//! The user's identity in a client (SPEC appendix G,
//! docs/identitet/README.md): who is logged in, and the one thread that
//! holds the key.
//!
//! The identity is a key and an ID service's certificate for it
//! ([`crate::client::Identity`]). In a client it lives in a thread of
//! the process that has the window, and nowhere else (SPEC-G.2.5): the
//! client asks that thread over a channel to make an account, to open
//! one, to forget it, or to assert who the user is to a page's server,
//! and gets back who is logged in, never the key. A process that runs a
//! page has no way to this thread: what a page asks for reaches it only
//! as a job the client decided to give it, for the origin the client
//! fetched the page from.
//!
//! The thread also does what must not hold up a window: a password's
//! key takes about a second to work out, and a certificate is renewed
//! over the network. How a service is reached is the client's to say
//! ([`Connect`]): nothing here knows of a network.

use crate::brev::{Letter, Mailbox, Refused};
use crate::client::{self, Failure, Identity, Transport};
use crate::keep::{assertion_now, Keep};
use std::sync::mpsc::{channel, Receiver, Sender};
/// The text of a letter is held in this from the window to the wallet,
/// and wiped when it is dropped.
pub use zeroize::Zeroizing;

/// How the wallet reaches the service at a host.
pub type Connect = Box<dyn Fn(&str) -> Box<dyn Transport> + Send>;

/// The time, in seconds since 1970.
pub type Clock = Box<dyn Fn() -> u64 + Send>;

/// The computer's clock.
pub fn system_clock() -> Clock {
    Box::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    })
}

/// A transport that is made when it is first used: an assertion with a
/// certificate that has days left reaches for no service at all.
struct Lazy<'a> {
    connect: &'a Connect,
    host: String,
    made: Option<Box<dyn Transport>>,
}

impl Lazy<'_> {
    fn made(&mut self) -> &mut dyn Transport {
        let (connect, host) = (self.connect, &self.host);
        &mut **self.made.get_or_insert_with(|| connect(host))
    }
}

impl Transport for Lazy<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.made().post(verb, body)
    }

    fn key_file(&mut self) -> Result<String, String> {
        self.made().key_file()
    }
}

/// Who is logged in, as the client's own surface shows it and as a
/// question to the user says it (SPEC-G.2.1). Nothing of the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    /// The account's name.
    pub name: String,
    /// The ID service that vouches for it: its host.
    pub service: String,
    /// The account's number at the service.
    pub account: [u8; 16],
}

impl Who {
    fn of(identity: &Identity) -> Who {
        let said = identity.who();
        Who {
            name: said.name,
            service: said.issuer,
            account: said.uid,
        }
    }

    /// The first eight bytes of the account's number in groups of four
    /// digits, as a person reads it.
    pub fn account_text(&self) -> String {
        let mut out = String::new();
        for pair in self.account[..8].chunks(2) {
            out.push_str(&format!("{:02x}{:02x} ", pair[0], pair[1]));
        }
        out.push('…');
        out
    }
}

/// What the wallet is asked to do.
enum Job {
    /// Make an account (`new`) or open one, and be it from now on.
    Enter {
        new: bool,
        host: String,
        name: String,
        password: Vec<u8>,
    },
    /// Be nobody: the identity's file is forgotten.
    Leave,
    /// Assert who the user is to the server of the page at `origin`.
    Assert {
        ticket: u64,
        origin: String,
        challenge: Vec<u8>,
    },
    /// Something of Brev for the page at `origin` (SPEC appendix J).
    Brev {
        ticket: u64,
        origin: String,
        ask: BrevAsk,
    },
}

/// What a page asks of Brev, as the client passes it on (SPEC-J.2.2 to
/// SPEC-J.2.4), for the origin the client fetched the page from.
pub enum BrevAsk {
    /// `msg_device`: publish ([`crate::brev::OP_PUBLISH`]) or prove
    /// ([`crate::brev::OP_PROVE`]) the device for the relay's challenge.
    Device {
        /// What to do.
        op: u8,
        /// The relay's challenge.
        challenge: Vec<u8>,
    },
    /// `msg_seal`: seal `text` to a bundle or in a session.
    Seal {
        /// [`crate::brev::TO_BUNDLE`] or [`crate::brev::TO_SESSION`].
        to: u8,
        /// The bundle, or the session's id.
        recipient: Vec<u8>,
        /// The payload's art: [`crate::brev::ART_TEXT`] or
        /// [`crate::brev::ART_DATA`] (beslut 23).
        art: u8,
        /// The text: wiped when the job is done.
        text: Zeroizing<Vec<u8>>,
        /// The user has said yes to the account in the client's row.
        approved: bool,
    },
    /// `msg_open`: open an envelope.
    Open {
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// `msg_talk` (SPEC-K.2.7): try a recipient as `Seal` would and seal
    /// nothing; the answer is the recipient's device (16 bytes), then the
    /// account's ID service with its length in one byte and its name, for
    /// the client alone (SPEC-K.2.10).
    Talk {
        /// [`crate::brev::TO_BUNDLE`] or [`crate::brev::TO_SESSION`].
        to: u8,
        /// The bundle, or the session's id.
        recipient: Vec<u8>,
        /// The user has said yes to the account in the client's row.
        approved: bool,
    },
}

/// What the wallet says back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// Who is logged in now: said once when the client starts, after a
    /// login or a new account that went well, and after a logout.
    Who(Option<Who>),
    /// A login or a new account did not go: why, in the user's words.
    /// Whoever was logged in before still is.
    Refused(String),
    /// The service was reached and gave no new certificate for the
    /// identity (the account is gone there, or the service is at fault):
    /// why, in the user's words, for the client to show beside who is
    /// logged in. An empty text takes it back: a certificate came.
    Trouble(String),
    /// The answer to an [`Wallet::assert`]: the assertion, or why there
    /// is none (SPEC-G.2.3).
    Asserted {
        /// The ticket the client gave the job.
        ticket: u64,
        /// The assertion, or why not.
        answer: Result<Vec<u8>, Unsigned>,
    },
    /// The answer to a [`Wallet::brev`]: the bytes the page is given in
    /// `MSG_DONE`, or why there are none (SPEC-J.2.5).
    Brev {
        /// The ticket the client gave the job.
        ticket: u64,
        /// The answer's bytes, or why not.
        answer: Result<Vec<u8>, Refused>,
    },
}

/// Why a page gets no assertion from the wallet (SPEC-G.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsigned {
    /// Nobody is logged in, or the identity signs nothing for this: the
    /// page is told `E_DENIED`.
    Denied,
    /// The certificate has run out and no new one came: its service
    /// could not be reached, or gave none. The page is told `E_NET`,
    /// which is not the user's no.
    Net,
}

/// A client's handle on the thread that holds the identity.
pub struct Wallet {
    jobs: Sender<Job>,
    who: Option<Who>,
    /// The thread has said who the kept identity is.
    known: bool,
    /// A login or a new account is under way.
    entering: bool,
}

impl Wallet {
    /// Start the thread. The identity kept in `keep` is read there, and
    /// who it is comes first of all as [`Done::Who`]; everything the
    /// thread says goes to `report`, which hands it to the client
    /// ([`Wallet::heard`]) and wakes the window.
    pub fn start(
        keep: Keep,
        connect: Connect,
        clock: Clock,
        report: impl Fn(Done) + Send + 'static,
    ) -> Wallet {
        let (jobs, asked) = channel();
        let spawned = std::thread::Builder::new()
            .name("vy-identity".into())
            .spawn(move || run(&keep, &connect, &clock, &asked, &report));
        if let Err(e) = spawned {
            eprintln!("vy-id: no identity in this run: {e}");
        }
        Wallet {
            jobs,
            who: None,
            known: false,
            entering: false,
        }
    }

    /// Who is logged in, as far as the thread has said.
    pub fn who(&self) -> Option<&Who> {
        self.who.as_ref()
    }

    /// The thread has read the kept identity: until then nobody is known
    /// to be logged in, and nobody is known not to be.
    pub fn known(&self) -> bool {
        self.known
    }

    /// A login or a new account is being worked on.
    pub fn entering(&self) -> bool {
        self.entering
    }

    /// Make the account `name` at `host` with `password` (`new`), or
    /// open it. Answered with [`Done::Who`] or [`Done::Refused`].
    pub fn enter(&mut self, new: bool, host: &str, name: &str, password: String) {
        self.entering = self
            .jobs
            .send(Job::Enter {
                new,
                host: host.to_string(),
                name: name.to_string(),
                password: password.into_bytes(),
            })
            .is_ok();
    }

    /// Log out. Answered with [`Done::Who`] of nobody.
    pub fn leave(&mut self) {
        let _ = self.jobs.send(Job::Leave);
    }

    /// Ask for an assertion for the page at `origin` over `challenge`.
    /// Answered with [`Done::Asserted`] carrying `ticket`; false when the
    /// thread is gone, and then no answer comes.
    pub fn assert(&self, ticket: u64, origin: &str, challenge: Vec<u8>) -> bool {
        self.jobs
            .send(Job::Assert {
                ticket,
                origin: origin.to_string(),
                challenge,
            })
            .is_ok()
    }

    /// Ask something of Brev for the page at `origin` (SPEC appendix J).
    /// Answered with [`Done::Brev`] carrying `ticket`; false when the
    /// thread is gone, and then no answer comes.
    pub fn brev(&self, ticket: u64, origin: &str, ask: BrevAsk) -> bool {
        self.jobs
            .send(Job::Brev {
                ticket,
                origin: origin.to_string(),
                ask,
            })
            .is_ok()
    }

    /// Take in what the thread said: the client calls this with every
    /// [`Done`] before it acts on it.
    pub fn heard(&mut self, done: &Done) {
        match done {
            Done::Who(who) => {
                self.who = who.clone();
                self.known = true;
                self.entering = false;
            }
            Done::Refused(_) => self.entering = false,
            Done::Asserted { .. } | Done::Brev { .. } | Done::Trouble(_) => {}
        }
    }
}

/// How long the service is left alone after a try for a new certificate
/// gave none, in seconds: a request for an assertion within that time
/// is made with the certificate there is, or fails as the last did.
pub const RENEW_RETRY_S: u64 = 60;

/// Why a login or a new account did not go, for the user.
fn words(why: &Failure) -> String {
    match why {
        Failure::Name => {
            "Namnet ska vara 3–20 tecken: a–z, 0–9 och _, med en bokstav först.".to_string()
        }
        Failure::Password => {
            format!(
                "Lösenordet ska vara minst {} tecken och inte vara namnet.",
                crate::PASSWORD_MIN
            )
        }
        Failure::Taken => "Namnet är upptaget hos den här tjänsten.".to_string(),
        Failure::Code => {
            "Koden gäller inte. Hämta en ny på kontots sida i webbläsaren.".to_string()
        }
        Failure::Wrong => "Fel namn eller lösenord.".to_string(),
        Failure::Wait => "För många försök. Vänta en stund och försök igen.".to_string(),
        Failure::Network(_) => "ID-tjänsten gick inte att nå.".to_string(),
        Failure::Refused(status, _) => format!("ID-tjänsten svarade nej ({status})."),
        Failure::Service(_) => {
            "ID-tjänsten svarade något som inte stämmer. Ingenting är sparat.".to_string()
        }
    }
}

/// Said beside who is logged in when Brev's file was there and not read
/// (granskning 0111, fynd 8): steg 1's, or another account's.
pub const BREV_LOST: &str = "Brevs nycklar på den här datorn gick inte att läsa (från en tidigare version av Vy, eller ett annat kontos). Vy har gjort en ny enhet för Brev: dina kontakter ser den som ny, och brev som väntade på den gamla enheten går förlorade.";

/// The thread: the only place the identity is.
fn run(
    keep: &Keep,
    connect: &Connect,
    clock: &Clock,
    asked: &Receiver<Job>,
    report: &dyn Fn(Done),
) {
    // A file that is there and is not an identity this client reads (a
    // later client's, or one a disk gave back wrong) is nobody logged
    // in, and is left as it is: no login writes over it.
    let mut unread = false;
    let mut identity = match keep.load() {
        Ok(identity) => identity,
        Err(e) => {
            eprintln!(
                "vy-id: the identity in {} is not read: {e}",
                keep.path().display()
            );
            unread = true;
            None
        }
    };
    // When a try for a new certificate last gave none, by the clock: the
    // service is not asked again at every request (`RENEW_RETRY_S`).
    let mut renew_failed: Option<u64> = None;
    let mut troubled = false;
    // Brev's devices and sessions, beside the identity: never a letter.
    let brev_path = keep.brev_path();
    let loaded = identity.as_ref().map(|i| Mailbox::load(&brev_path, i));
    let lost = loaded.as_ref().is_some_and(|(_, lost)| *lost);
    let mut mailbox = loaded.map(|(mailbox, _)| mailbox);
    report(Done::Who(identity.as_ref().map(Who::of)));
    if lost {
        report(Done::Trouble(BREV_LOST.to_string()));
    }
    for job in asked {
        match job {
            Job::Enter {
                new,
                host,
                name,
                mut password,
            } => {
                if unread {
                    password.fill(0);
                    std::hint::black_box(&password);
                    report(Done::Refused(format!(
                        "Filen {} finns redan och går inte att läsa som en identitet. Den skrivs inte över: flytta undan den och försök igen.",
                        keep.path().display()
                    )));
                    continue;
                }
                let mut service = Lazy {
                    connect,
                    host: host.clone(),
                    made: None,
                };
                // A name with a code is an account made in a browser, taken
                // here with a password of its own, whichever key was pressed.
                let new = new || name.contains('+');
                let got = match std::str::from_utf8(&password) {
                    Ok(text) if new => client::register(&mut service, &host, &name, text, clock()),
                    Ok(text) => client::login(&mut service, &host, &name, text, clock()),
                    Err(_) => Err(Failure::Password),
                };
                // The password has done its work.
                password.fill(0);
                std::hint::black_box(&password);
                match got {
                    Ok(entered) => {
                        if let Err(e) = keep.save(&entered) {
                            eprintln!(
                                "vy-id: logged in for this run only: {} is not written: {e}",
                                keep.path().display()
                            );
                        }
                        report(Done::Who(Some(Who::of(&entered))));
                        // The account's own mailbox, or a new one: another
                        // account's is never this one's.
                        let (loaded, lost) = Mailbox::load(&brev_path, &entered);
                        if lost {
                            report(Done::Trouble(BREV_LOST.to_string()));
                        }
                        mailbox = Some(loaded);
                        identity = Some(entered);
                        renew_failed = None;
                        troubled = false;
                    }
                    Err(why) => report(Done::Refused(words(&why))),
                }
            }
            Job::Leave => {
                identity = None;
                mailbox = None;
                renew_failed = None;
                troubled = false;
                let left = keep.forget();
                report(Done::Who(None));
                if let Err(e) = left {
                    eprintln!(
                        "vy-id: logged out, but {} is not removed: {e}",
                        keep.path().display()
                    );
                    // Said to the user too: at the next start the file
                    // would be an identity again.
                    report(Done::Trouble(format!(
                        "Du är utloggad nu, men filen {} gick inte att ta bort: ta bort den själv, annars är du inloggad igen nästa gång Vy startar.",
                        keep.path().display()
                    )));
                }
            }
            Job::Assert {
                ticket,
                origin,
                challenge,
            } => {
                let now = clock();
                let renew_now =
                    renew_failed.is_none_or(|at| now >= at.saturating_add(RENEW_RETRY_S));
                // What a try for a new certificate gave, when it gave none.
                let mut failed = None;
                let mut renewed = false;
                let answer = match identity.as_mut() {
                    None => Err(Unsigned::Denied),
                    Some(identity) => {
                        let mut service = Lazy {
                            connect,
                            host: identity.issuer().to_string(),
                            made: None,
                        };
                        let made = assertion_now(
                            &mut service,
                            identity,
                            &origin,
                            &challenge,
                            now,
                            renew_now,
                        );
                        match made {
                            Ok(Some(made)) => {
                                if made.renewed {
                                    // Not saved, it is asked for again
                                    // at the next start: nothing is lost.
                                    let _ = keep.save(identity);
                                    renewed = true;
                                }
                                failed = made.failed;
                                Ok(made.assertion)
                            }
                            Ok(None) => Err(Unsigned::Denied),
                            // No certificate that holds: not the
                            // user's no (SPEC-G.2.3).
                            Err(why) => {
                                failed = Some(why);
                                Err(Unsigned::Net)
                            }
                        }
                    }
                };
                report(Done::Asserted { ticket, answer });
                if renewed {
                    renew_failed = None;
                    if std::mem::take(&mut troubled) {
                        report(Done::Trouble(String::new()));
                    }
                } else if let Some(why) = failed.filter(|_| renew_now) {
                    renew_failed = Some(now);
                    // A service that is away says nothing of the
                    // account; one that answers and gives none does.
                    if !matches!(why, Failure::Network(_)) && !troubled {
                        troubled = true;
                        report(Done::Trouble(format!(
                            "ID-tjänsten ger inget nytt certifikat för kontot: {} Logga ut och in igen.",
                            words(&why)
                        )));
                    }
                }
            }
            Job::Brev {
                ticket,
                origin,
                ask,
            } => {
                // A certificate about to run out is renewed first, as for
                // an assertion: what a device introduces itself with is the
                // identity's newest (beslut 17).
                let now = clock();
                let renew_now =
                    renew_failed.is_none_or(|at| now >= at.saturating_add(RENEW_RETRY_S));
                if let Some(identity) = identity.as_mut().filter(|i| {
                    renew_now && now.saturating_add(crate::keep::RENEW_AHEAD_S) >= i.who().expires
                }) {
                    let mut service = Lazy {
                        connect,
                        host: identity.issuer().to_string(),
                        made: None,
                    };
                    match client::renew(&mut service, identity, now) {
                        Ok(()) => {
                            let _ = keep.save(identity);
                            renew_failed = None;
                        }
                        Err(_) => renew_failed = Some(now),
                    }
                }
                let answer = match (identity.as_ref(), mailbox.as_mut()) {
                    (Some(identity), Some(mailbox)) => {
                        // An envelope that does not open changes nothing,
                        // and the file is not written again for it
                        // (granskning 0109, fynd 2).
                        let opening = matches!(ask, BrevAsk::Open { .. });
                        let answer = match ask {
                            BrevAsk::Device { op, challenge } => {
                                mailbox.device(identity, &origin, op, &challenge, now)
                            }
                            BrevAsk::Seal {
                                to,
                                recipient,
                                art,
                                text,
                                approved,
                            } => {
                                let letter = Letter {
                                    to,
                                    recipient: &recipient,
                                    art,
                                    text: &text,
                                    approved,
                                };
                                mailbox.seal(identity, &origin, letter, now)
                            }
                            BrevAsk::Open { envelope } => mailbox
                                .open(identity, &origin, &envelope, now)
                                .map(|text| text.to_vec()),
                            BrevAsk::Talk {
                                to,
                                recipient,
                                approved,
                            } => mailbox
                                .talk(identity, &origin, to, &recipient, approved, now)
                                .map(|(device, name, service)| {
                                    let n = [service.len().min(255) as u8];
                                    let host = &service.as_bytes()[..usize::from(n[0])];
                                    [&device[..], &n, host, name.as_bytes()].concat()
                                }),
                        };
                        // Every answer but a refusal before anything was
                        // done may have changed a key or a session.
                        let unchanged = matches!(
                            answer,
                            Err(Refused::Denied | Refused::Yes(_) | Refused::Expired)
                        ) || (opening && matches!(answer, Err(Refused::Arg)));
                        if !unchanged {
                            if let Err(e) = mailbox.save(&brev_path) {
                                eprintln!(
                                    "vy-id: Brev's keys for this run only: {} is not written: {e}",
                                    brev_path.display()
                                );
                            }
                        }
                        answer
                    }
                    _ => Err(Refused::Denied),
                };
                report(Done::Brev { ticket, answer });
            }
        }
    }
}

/// A world for the tests of a client that holds an identity: an ID
/// service in this process, a clock the test moves, and a switch that
/// makes the service unreachable. Built for this crate's own tests and,
/// with the feature `test-world`, for a client's.
#[cfg(any(test, feature = "test-world"))]
pub mod world {
    use super::{Clock, Connect};
    use crate::client::Transport;
    use crate::service::{Limits, Service};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    /// The service's host in these tests.
    pub const HOST: &str = "id.exempel.test";
    /// 2026-12-10 in seconds since 1970.
    pub const NOW: u64 = 1_796_860_800;
    /// A password long enough for the service.
    pub const PASSWORD: &str = "en lång fras om älgar";

    /// An ID service in this process, a clock the test moves, and a
    /// switch that makes the service unreachable.
    #[derive(Clone)]
    pub struct World {
        /// The service.
        pub service: Arc<Mutex<Service>>,
        /// The time, in seconds since 1970.
        pub now: Arc<AtomicU64>,
        /// True while the service cannot be reached.
        pub down: Arc<Mutex<bool>>,
        /// How many times the service has been asked, reached or not.
        pub asked: Arc<AtomicU64>,
    }

    struct Direct(World);

    impl Transport for Direct {
        fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
            self.0.asked.fetch_add(1, Ordering::SeqCst);
            if *self.0.down.lock().unwrap() {
                return Err("no route".into());
            }
            let now = self.0.now.load(Ordering::SeqCst) * 1000;
            let answer = self.0.service.lock().unwrap().reply(verb, body, now, None);
            Ok((answer.status, answer.body))
        }

        fn key_file(&mut self) -> Result<String, String> {
            self.0.asked.fetch_add(1, Ordering::SeqCst);
            if *self.0.down.lock().unwrap() {
                return Err("no route".into());
            }
            Ok(self.0.service.lock().unwrap().key_file())
        }
    }

    impl Default for World {
        fn default() -> World {
            World::new()
        }
    }

    impl World {
        /// A service with no accounts, up, at [`NOW`].
        pub fn new() -> World {
            let mut n = 1u64;
            let random: crate::service::Random = Box::new(move |out: &mut [u8]| {
                for chunk in out.chunks_mut(8) {
                    n = n
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    chunk.copy_from_slice(&n.to_le_bytes()[..chunk.len()]);
                }
            });
            let limits = Limits {
                kdf: crate::Kdf::LEAST,
                ..Limits::default()
            };
            World {
                service: Arc::new(Mutex::new(Service::in_memory(
                    HOST, &[7u8; 32], limits, random,
                ))),
                now: Arc::new(AtomicU64::new(NOW)),
                down: Arc::new(Mutex::new(false)),
                asked: Arc::new(AtomicU64::new(0)),
            }
        }

        /// How a wallet reaches this world's service, whatever host it names.
        pub fn connect(&self) -> Connect {
            let world = self.clone();
            Box::new(move |_host| Box::new(Direct(world.clone())))
        }

        /// This world's clock.
        pub fn clock(&self) -> Clock {
            let now = self.now.clone();
            Box::new(move || now.load(Ordering::SeqCst))
        }

        /// The service as a page's server that trusts it names it.
        pub fn trusted(&self) -> [crate::Issuer<'static>; 1] {
            [crate::Issuer {
                host: HOST,
                key: self.service.lock().unwrap().public_key(),
            }]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::world::{World, HOST, NOW, PASSWORD};
    use super::*;
    use crate::service::Limits;
    use std::sync::atomic::Ordering;

    /// A wallet over `world` that keeps its identity in `keep`, and what
    /// it says.
    fn wallet(world: &World, keep: &Keep) -> (Wallet, Receiver<Done>) {
        let (said, heard) = channel();
        let wallet = Wallet::start(keep.clone(), world.connect(), world.clock(), move |d| {
            let _ = said.send(d);
        });
        (wallet, heard)
    }

    fn next(wallet: &mut Wallet, heard: &Receiver<Done>) -> Done {
        let done = heard
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the wallet answers");
        wallet.heard(&done);
        done
    }

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vy-wallet-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// SPEC-G.2.5, SPEC-G.2.4: the wallet makes an account, is it from
    /// then on and after a restart with no service asked, asserts who
    /// the user is for the origin and the question it is given, and is
    /// nobody after a logout, with nothing left on disk. What it says is
    /// who is logged in, never a byte of the key.
    #[test]
    fn spec_g_2_5_the_wallet_holds_the_identity_and_says_only_who() {
        let dir = scratch("holds");
        let keep = Keep::at(dir.join("identity"));
        let world = World::new();
        let (mut w, heard) = wallet(&world, &keep);
        assert!(!w.known());
        assert_eq!(next(&mut w, &heard), Done::Who(None));
        assert!(w.known() && w.who().is_none());

        // Nobody: nothing to assert, and no service is asked.
        assert!(w.assert(1, "vy://spel.example", b"q".to_vec()));
        assert_eq!(
            next(&mut w, &heard),
            Done::Asserted {
                ticket: 1,
                answer: Err(Unsigned::Denied)
            }
        );
        assert_eq!(world.asked.load(Ordering::SeqCst), 0);

        w.enter(true, HOST, "ada", PASSWORD.to_string());
        assert!(w.entering());
        let Done::Who(Some(who)) = next(&mut w, &heard) else {
            panic!("a new account");
        };
        assert!(!w.entering());
        assert_eq!((who.name.as_str(), who.service.as_str()), ("ada", HOST));
        assert_eq!(w.who(), Some(&who));
        let kept = std::fs::read(keep.path()).unwrap();
        assert!(kept.starts_with(b"VYI1"));
        // What was said of the identity has nothing of its file's key in
        // it: the 32 bytes of the seed are in no field.
        let said = format!("{who:?}");
        assert!(!said.contains(&crate::hex(&kept[kept.len() - 60..kept.len() - 28])));

        // An assertion a server takes, for this origin and question only.
        assert!(w.assert(7, "vy://spel.example", b"question".to_vec()));
        let Done::Asserted {
            ticket: 7,
            answer: Ok(assertion),
        } = next(&mut w, &heard)
        else {
            panic!("an assertion");
        };
        let trusted = world.trusted();
        let said =
            crate::verify_assertion(&assertion, "vy://spel.example", b"question", NOW, &trusted)
                .unwrap();
        assert_eq!((said.name.as_str(), said.uid), ("ada", who.account));
        assert!(crate::verify_assertion(
            &assertion,
            "vy://annan.example",
            b"question",
            NOW,
            &trusted
        )
        .is_err());
        // What no identity signs: a no, not a crash.
        assert!(w.assert(8, "vy://spel.example", Vec::new()));
        assert_eq!(
            next(&mut w, &heard),
            Done::Asserted {
                ticket: 8,
                answer: Err(Unsigned::Denied)
            }
        );

        // A new run: the same identity, and the service is not asked.
        drop(w);
        let before = world.asked.load(Ordering::SeqCst);
        let (mut w, heard) = wallet(&world, &keep);
        assert_eq!(next(&mut w, &heard), Done::Who(Some(who.clone())));
        assert!(w.assert(9, "vy://spel.example", b"q".to_vec()));
        assert!(matches!(
            next(&mut w, &heard),
            Done::Asserted {
                ticket: 9,
                answer: Ok(_)
            }
        ));
        assert_eq!(world.asked.load(Ordering::SeqCst), before);

        // Logged out: nobody, and nothing on disk.
        w.leave();
        assert_eq!(next(&mut w, &heard), Done::Who(None));
        assert!(w.who().is_none());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(w.assert(10, "vy://spel.example", b"q".to_vec()));
        assert_eq!(
            next(&mut w, &heard),
            Done::Asserted {
                ticket: 10,
                answer: Err(Unsigned::Denied)
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-J.2.7: the thread does Brev's work for the client, as it does
    /// assertions: a device published, a letter sealed and opened between
    /// two accounts of one service, with the mailbox kept beside the
    /// identity and gone with it at a logout, after which nothing is
    /// sealed. What the thread says is never a key.
    #[test]
    fn brev_the_wallet_thread_seals_opens_and_forgets_at_a_logout() {
        use crate::brev::{OP_PUBLISH, TO_BUNDLE};
        let dir = scratch("brev");
        let world = World::new();
        let origin = "vy://brev.exempel.test";
        let challenge = b"a challenge".to_vec();
        let mut sides = Vec::new();
        for name in ["ada", "bosse"] {
            let keep = Keep::at(dir.join(name).join("identity"));
            let (mut w, heard) = wallet(&world, &keep);
            next(&mut w, &heard);
            w.enter(true, HOST, name, PASSWORD.to_string());
            assert!(matches!(next(&mut w, &heard), Done::Who(Some(_))));
            sides.push((w, heard, keep));
        }
        let ask = |w: &mut Wallet, heard: &Receiver<Done>, ticket: u64, ask: BrevAsk| {
            assert!(w.brev(ticket, origin, ask));
            match next(w, heard) {
                Done::Brev { ticket: t, answer } if t == ticket => answer,
                other => panic!("{other:?}"),
            }
        };
        let (w, heard, keep) = &mut sides[1];
        let publication = ask(
            w,
            heard,
            1,
            BrevAsk::Device {
                op: OP_PUBLISH,
                challenge: challenge.clone(),
            },
        )
        .unwrap();
        assert!(keep.brev_path().exists(), "the mailbox is kept");
        let bundle = vy_brev::verify_publication(&publication, origin, &challenge)
            .unwrap()
            .bundle();
        let (w, heard, _) = &mut sides[0];
        let seal = |text: &[u8], approved| BrevAsk::Seal {
            to: TO_BUNDLE,
            recipient: bundle.clone(),
            art: crate::brev::ART_TEXT,
            text: Zeroizing::new(text.to_vec()),
            approved,
        };
        assert!(matches!(
            ask(w, heard, 2, seal(b"hej", false)),
            Err(Refused::Yes(ref p)) if p.name == "bosse"
        ));
        let answer = ask(w, heard, 3, seal(b"hej", true)).unwrap();
        let (w, heard, keep) = &mut sides[1];
        let opened = ask(
            w,
            heard,
            4,
            BrevAsk::Open {
                envelope: answer[32..].to_vec(),
            },
        )
        .unwrap();
        assert!(opened.ends_with(b"hej"));
        // A logout: the mailbox's file is gone with the identity's, and
        // nothing is sealed or opened after it.
        let path = keep.brev_path();
        w.leave();
        assert_eq!(next(w, heard), Done::Who(None));
        assert!(!path.exists());
        assert_eq!(
            ask(
                w,
                heard,
                5,
                BrevAsk::Open {
                    envelope: answer[32..].to_vec()
                }
            ),
            Err(Refused::Denied)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Granskning 0111, fynd 8: a Brev file the wallet does not read
    /// (steg 1's, `VYM2`) is said to the user beside who is logged in,
    /// after a restart and after a login, and that letters waiting for the
    /// old device are lost; a file it reads says nothing.
    #[test]
    fn brev_a_file_the_wallet_does_not_read_is_said_to_the_user() {
        use crate::brev::OP_PUBLISH;
        let dir = scratch("brev-lost");
        let world = World::new();
        let keep = Keep::at(dir.join("a").join("identity"));
        let (mut w, heard) = wallet(&world, &keep);
        next(&mut w, &heard);
        w.enter(true, HOST, "ada", PASSWORD.to_string());
        let Done::Who(Some(ada)) = next(&mut w, &heard) else {
            panic!("a new account");
        };
        let publish = |w: &mut Wallet, heard: &Receiver<Done>, ticket: u64| {
            let ask = BrevAsk::Device {
                op: OP_PUBLISH,
                challenge: b"a challenge".to_vec(),
            };
            assert!(w.brev(ticket, "vy://brev.exempel.test", ask));
            matches!(next(w, heard), Done::Brev { answer: Ok(_), .. })
        };
        assert!(publish(&mut w, &heard, 1));
        // A new run with the file as it was: nothing to say.
        drop(w);
        let (mut w, heard) = wallet(&world, &keep);
        assert_eq!(next(&mut w, &heard), Done::Who(Some(ada.clone())));
        assert!(
            publish(&mut w, &heard, 2),
            "the next thing said is the answer"
        );
        // The file as steg 1 began it.
        drop(w);
        let mut steg_1 = std::fs::read(keep.brev_path()).unwrap();
        steg_1[..4].copy_from_slice(b"VYM2");
        std::fs::write(keep.brev_path(), &steg_1).unwrap();
        let (mut w, heard) = wallet(&world, &keep);
        assert_eq!(next(&mut w, &heard), Done::Who(Some(ada.clone())));
        assert_eq!(next(&mut w, &heard), Done::Trouble(BREV_LOST.to_string()));
        assert!(BREV_LOST.contains("ny enhet") && BREV_LOST.contains("går förlorade"));
        assert!(publish(&mut w, &heard, 3), "a new device");
        drop(w);
        // A login on a computer where such a file waits says it too.
        let other = Keep::at(dir.join("b").join("identity"));
        std::fs::create_dir_all(other.brev_path().parent().unwrap()).unwrap();
        std::fs::write(other.brev_path(), &steg_1).unwrap();
        let (mut w, heard) = wallet(&world, &other);
        assert_eq!(next(&mut w, &heard), Done::Who(None));
        w.enter(false, HOST, "ada", PASSWORD.to_string());
        assert!(matches!(next(&mut w, &heard), Done::Who(Some(_))));
        assert_eq!(next(&mut w, &heard), Done::Trouble(BREV_LOST.to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A login that does not go says why in the user's words, and whoever
    /// was logged in before still is; an account opened on a second
    /// computer is the same account.
    #[test]
    fn a_login_that_fails_changes_nothing() {
        let dir = scratch("login");
        let world = World::new();
        let keep = Keep::at(dir.join("a").join("identity"));
        let (mut w, heard) = wallet(&world, &keep);
        next(&mut w, &heard);
        w.enter(true, HOST, "ada", PASSWORD.to_string());
        let Done::Who(Some(ada)) = next(&mut w, &heard) else {
            panic!("a new account");
        };
        for (new, name, password, part) in [
            (false, "ada", "fel lösenord här", "Fel namn eller lösenord"),
            (false, "bea", PASSWORD, "Fel namn eller lösenord"),
            (true, "ada", PASSWORD, "upptaget"),
            (true, "Ada Lovelace", PASSWORD, "Namnet ska vara"),
            (true, "bea", "kort", "minst 10 tecken"),
        ] {
            w.enter(new, HOST, name, password.to_string());
            let Done::Refused(why) = next(&mut w, &heard) else {
                panic!("{name} got in");
            };
            assert!(why.contains(part), "{name}: {why}");
            assert_eq!(w.who(), Some(&ada), "still logged in as before");
            assert!(!w.entering());
        }
        *world.down.lock().unwrap() = true;
        w.enter(false, HOST, "ada", PASSWORD.to_string());
        assert_eq!(
            next(&mut w, &heard),
            Done::Refused("ID-tjänsten gick inte att nå.".to_string())
        );
        *world.down.lock().unwrap() = false;

        // The same account from another computer's client.
        let other = Keep::at(dir.join("b").join("identity"));
        let (mut second, heard2) = wallet(&world, &other);
        assert_eq!(next(&mut second, &heard2), Done::Who(None));
        second.enter(false, HOST, "ada", PASSWORD.to_string());
        let Done::Who(Some(there)) = next(&mut second, &heard2) else {
            panic!("the account opens");
        };
        assert_eq!(there, ada);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-G.2.3: a certificate that has run out is renewed with the key
    /// alone when the page asks, and kept; when the service cannot be
    /// reached the answer is `E_NET`, the identity is as it was, and the
    /// service is not asked again for a minute.
    #[test]
    fn spec_g_2_3_a_certificate_that_has_run_out_is_renewed_or_e_net() {
        let dir = scratch("renew");
        let world = World::new();
        let keep = Keep::at(dir.join("identity"));
        let (mut w, heard) = wallet(&world, &keep);
        next(&mut w, &heard);
        w.enter(true, HOST, "ada", PASSWORD.to_string());
        next(&mut w, &heard);
        let week = Limits::default().cert_s;
        let later = NOW + week + 60;
        world.now.store(later, Ordering::SeqCst);

        *world.down.lock().unwrap() = true;
        let kept = std::fs::read(keep.path()).unwrap();
        assert!(w.assert(1, "vy://spel.example", b"q".to_vec()));
        assert_eq!(
            next(&mut w, &heard),
            Done::Asserted {
                ticket: 1,
                answer: Err(Unsigned::Net)
            }
        );
        assert_eq!(std::fs::read(keep.path()).unwrap(), kept);

        // The service is left alone for a while after that: a request
        // right away is answered as the last was, and asks nobody
        // (review 0069:8).
        *world.down.lock().unwrap() = false;
        let asked = world.asked.load(Ordering::SeqCst);
        assert!(w.assert(2, "vy://spel.example", b"q".to_vec()));
        assert_eq!(
            next(&mut w, &heard),
            Done::Asserted {
                ticket: 2,
                answer: Err(Unsigned::Net)
            }
        );
        assert_eq!(world.asked.load(Ordering::SeqCst), asked);

        let later = later + RENEW_RETRY_S;
        world.now.store(later, Ordering::SeqCst);
        assert!(w.assert(3, "vy://spel.example", b"q".to_vec()));
        let Done::Asserted {
            ticket: 3,
            answer: Ok(assertion),
        } = next(&mut w, &heard)
        else {
            panic!("renewed and asserted");
        };
        let trusted = world.trusted();
        let said = crate::verify_assertion(&assertion, "vy://spel.example", b"q", later, &trusted)
            .unwrap();
        assert_eq!(said.expires, later + week);
        assert_ne!(
            std::fs::read(keep.path()).unwrap(),
            kept,
            "the new certificate is kept"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
