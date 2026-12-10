//! The user's identity in the client (SPEC appendix G,
//! docs/identitet/README.md): who is logged in, and the one thread that
//! holds the key.
//!
//! The identity is a key and an ID service's certificate for it
//! (`vy_id::client::Identity`). It lives in a thread of the main
//! process, the one that has the window, and nowhere else (SPEC-G.2.5):
//! the shell asks that thread over a channel to make an account, to open
//! one, to forget it, or to assert who the user is to a page's server,
//! and gets back who is logged in, never the key. A tab process has no
//! way to this thread: what a page asks for reaches it only as a job the
//! shell decided to give it, for the origin the shell fetched the page
//! from.
//!
//! The thread also does what must not hold up the window: a password's
//! key takes about a second to work out, and a certificate is renewed
//! over the network.

use std::sync::mpsc::{channel, Receiver, Sender};
use vy_abi::err;
use vy_id::client::{self, Failure, Identity, Transport};
use vy_id::keep::{assertion_now, Keep};
use vy_proto::{NetClass, Options, Requester};

/// The most bytes of an answer from an ID service.
const ANSWER_MAX: u64 = 4096;

/// An ID service over HTTPS, or over HTTP when it is this machine
/// (SPEC-7.1.3).
pub struct Http {
    requester: Requester,
    base: String,
    class: NetClass,
}

impl Http {
    /// The service at `host` (`name` or `name:port`).
    pub fn to(host: &str) -> Http {
        let name = host.rsplit_once(':').map_or(host, |(name, port)| {
            if port.bytes().all(|b| b.is_ascii_digit()) {
                name
            } else {
                host
            }
        });
        let local = matches!(name, "localhost" | "127.0.0.1" | "[::1]");
        Http {
            // Nothing is cached: the directory is never made.
            requester: Requester::new(&Options::new(std::env::temp_dir().join("vy-id-http"))),
            base: format!("{}://{host}", if local { "http" } else { "https" }),
            class: if local {
                NetClass::Loopback
            } else {
                NetClass::Public
            },
        }
    }

    fn ask(&self, method: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.requester
            .request(
                method,
                &format!("{}{path}", self.base),
                body,
                self.class,
                ANSWER_MAX,
            )
            .map_err(|e| e.to_string())
    }
}

impl Transport for Http {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.ask("POST", &format!("{}{verb}", vy_id::PREFIX), body)
    }

    fn key_file(&mut self) -> Result<String, String> {
        match self.ask("GET", vy_id::WELL_KNOWN, b"")? {
            (200, body) => String::from_utf8(body).map_err(|e| e.to_string()),
            (status, _) => Err(format!("{} answered {status}", vy_id::WELL_KNOWN)),
        }
    }
}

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
    /// The answer to an [`Wallet::assert`]: the assertion, or the code
    /// the page gets (`E_DENIED`, `E_NET`; SPEC-G.2.3).
    Asserted {
        /// The ticket the shell gave the job.
        ticket: u64,
        /// The assertion or the code.
        answer: Result<Vec<u8>, i32>,
    },
}

/// The shell's handle on the thread that holds the identity.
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
    /// thread says goes to `report`, which hands it to the shell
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
            eprintln!("vy-shell: no identity in this run: {e}");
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

    /// Take in what the thread said: the shell calls this with every
    /// [`Done`] before it acts on it.
    pub fn heard(&mut self, done: &Done) {
        match done {
            Done::Who(who) => {
                self.who = who.clone();
                self.known = true;
                self.entering = false;
            }
            Done::Refused(_) => self.entering = false,
            Done::Asserted { .. } => {}
        }
    }
}

/// Why a login or a new account did not go, for the user.
fn words(why: &Failure) -> String {
    match why {
        Failure::Name => {
            "Namnet ska vara 3–20 tecken: a–z, 0–9 och _, med en bokstav först.".to_string()
        }
        Failure::Password => {
            format!(
                "Lösenordet ska vara minst {} tecken och inte vara namnet.",
                vy_id::PASSWORD_MIN
            )
        }
        Failure::Taken => "Namnet är upptaget hos den här tjänsten.".to_string(),
        Failure::Wrong => "Fel namn eller lösenord.".to_string(),
        Failure::Wait => "För många försök. Vänta en stund och försök igen.".to_string(),
        Failure::Network(_) => "ID-tjänsten gick inte att nå.".to_string(),
        Failure::Refused(status, _) => format!("ID-tjänsten svarade nej ({status})."),
        Failure::Service(_) => {
            "ID-tjänsten svarade något som inte stämmer. Ingenting är sparat.".to_string()
        }
    }
}

/// The thread: the only place the identity is.
fn run(
    keep: &Keep,
    connect: &Connect,
    clock: &Clock,
    asked: &Receiver<Job>,
    report: &dyn Fn(Done),
) {
    let mut identity = match keep.load() {
        Ok(identity) => identity,
        Err(e) => {
            // Left as it is: a file that is not an identity is not
            // written over by a login it was not meant for.
            eprintln!(
                "vy-shell: the identity in {} is not read: {e}",
                keep.path().display()
            );
            None
        }
    };
    report(Done::Who(identity.as_ref().map(Who::of)));
    for job in asked {
        match job {
            Job::Enter {
                new,
                host,
                name,
                mut password,
            } => {
                let mut service = Lazy {
                    connect,
                    host: host.clone(),
                    made: None,
                };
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
                                "vy-shell: logged in for this run only: {} is not written: {e}",
                                keep.path().display()
                            );
                        }
                        report(Done::Who(Some(Who::of(&entered))));
                        identity = Some(entered);
                    }
                    Err(why) => report(Done::Refused(words(&why))),
                }
            }
            Job::Leave => {
                identity = None;
                if let Err(e) = keep.forget() {
                    eprintln!(
                        "vy-shell: logged out, but {} is not removed: {e}",
                        keep.path().display()
                    );
                }
                report(Done::Who(None));
            }
            Job::Assert {
                ticket,
                origin,
                challenge,
            } => {
                let answer = match identity.as_mut() {
                    None => Err(err::E_DENIED),
                    Some(identity) => {
                        let mut service = Lazy {
                            connect,
                            host: identity.issuer().to_string(),
                            made: None,
                        };
                        match assertion_now(&mut service, identity, &origin, &challenge, clock()) {
                            Ok(Some(made)) => {
                                if made.renewed {
                                    // Not saved, it is asked for again
                                    // at the next start: nothing is lost.
                                    let _ = keep.save(identity);
                                }
                                Ok(made.assertion)
                            }
                            Ok(None) => Err(err::E_DENIED),
                            Err(Failure::Network(_)) => Err(err::E_NET),
                            Err(_) => Err(err::E_DENIED),
                        }
                    }
                };
                report(Done::Asserted { ticket, answer });
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use vy_id::service::{Limits, Service};

    /// The service's host in these tests.
    pub(crate) const HOST: &str = "id.exempel.test";
    /// 2026-12-10 in seconds since 1970.
    pub(crate) const NOW: u64 = 1_796_860_800;
    pub(crate) const PASSWORD: &str = "en lång fras om älgar";

    /// An ID service in this process, a clock the test moves, and a
    /// switch that makes the service unreachable.
    #[derive(Clone)]
    pub(crate) struct World {
        pub(crate) service: Arc<Mutex<Service>>,
        pub(crate) now: Arc<AtomicU64>,
        pub(crate) down: Arc<Mutex<bool>>,
        pub(crate) asked: Arc<AtomicU64>,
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

    impl World {
        pub(crate) fn new() -> World {
            let mut n = 1u64;
            let random: vy_id::service::Random = Box::new(move |out: &mut [u8]| {
                for chunk in out.chunks_mut(8) {
                    n = n
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    chunk.copy_from_slice(&n.to_le_bytes()[..chunk.len()]);
                }
            });
            let limits = Limits {
                kdf: vy_id::Kdf::LEAST,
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

        pub(crate) fn connect(&self) -> Connect {
            let world = self.clone();
            Box::new(move |_host| Box::new(Direct(world.clone())))
        }

        pub(crate) fn clock(&self) -> Clock {
            let now = self.now.clone();
            Box::new(move || now.load(Ordering::SeqCst))
        }

        pub(crate) fn trusted(&self) -> [vy_id::Issuer<'static>; 1] {
            [vy_id::Issuer {
                host: HOST,
                key: self.service.lock().unwrap().public_key(),
            }]
        }
    }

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
                answer: Err(err::E_DENIED)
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
        assert!(!said.contains(&vy_id::hex(&kept[kept.len() - 60..kept.len() - 28])));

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
            vy_id::verify_assertion(&assertion, "vy://spel.example", b"question", NOW, &trusted)
                .unwrap();
        assert_eq!((said.name.as_str(), said.uid), ("ada", who.account));
        assert!(vy_id::verify_assertion(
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
                answer: Err(err::E_DENIED)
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
                answer: Err(err::E_DENIED)
            }
        );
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
    /// reached the answer is `E_NET`, and the identity is as it was.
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
                answer: Err(err::E_NET)
            }
        );
        assert_eq!(std::fs::read(keep.path()).unwrap(), kept);

        *world.down.lock().unwrap() = false;
        assert!(w.assert(2, "vy://spel.example", b"q".to_vec()));
        let Done::Asserted {
            ticket: 2,
            answer: Ok(assertion),
        } = next(&mut w, &heard)
        else {
            panic!("renewed and asserted");
        };
        let trusted = world.trusted();
        let said = vy_id::verify_assertion(&assertion, "vy://spel.example", b"q", later, &trusted)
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
