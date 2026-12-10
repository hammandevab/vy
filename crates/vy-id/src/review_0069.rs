//! Review 0069 (docs/reviews/0069-vy-id-2b.md): what the reviewer tried
//! against the thread that holds a client's identity (`wallet`) and the
//! file it is kept in (`keep`). A test that is ignored is red on the
//! branch and names its finding; it asks for the right behaviour, and
//! turns green when the finding is fixed. The others hold, and are the
//! evidence for what the review page says holds.

use crate::client;
use crate::keep::{Keep, RENEW_AHEAD_S};
use crate::service::Limits;
use crate::wallet::world::{World, HOST, NOW, PASSWORD};
use crate::wallet::{Done, Unsigned, Wallet};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};

const ORIGIN: &str = "vy://spel.example";

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0069-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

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

fn asserted(wallet: &mut Wallet, heard: &Receiver<Done>, ticket: u64) -> Result<Vec<u8>, Unsigned> {
    assert!(wallet.assert(ticket, ORIGIN, b"question".to_vec()));
    match next(wallet, heard) {
        Done::Asserted { ticket: t, answer } if t == ticket => answer,
        other => panic!("not the answer to {ticket}: {other:?}"),
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// SPEC-G.2.5, SPEC-9.5.5: through a whole life of an identity (made,
/// used, renewed, opened again, logged out) nothing the thread says has
/// the key or the password in it, as bytes or as digits, and neither
/// has the password's place on disk: the file holds the key and never
/// the password, is its owner's alone also after a renewal wrote it
/// anew, and nothing is left under any name after the logout.
#[test]
fn review_0069_the_thread_says_nothing_of_the_key_or_the_password() {
    let dir = scratch("says");
    let keep = Keep::at(dir.join("identity"));
    let world = World::new();
    let (mut w, heard) = wallet(&world, &keep);
    let mut said = vec![next(&mut w, &heard)];
    w.enter(true, HOST, "ada", PASSWORD.to_string());
    said.push(next(&mut w, &heard));
    let file = std::fs::read(keep.path()).unwrap();
    let at = 4 + 1 + HOST.len() + 32;
    let seed = file[at..at + 32].to_vec();
    assert_eq!(
        ed25519_dalek::SigningKey::from_bytes(&seed.clone().try_into().unwrap())
            .verifying_key()
            .to_bytes(),
        keep.load().unwrap().unwrap().who().key,
        "these 32 bytes of the file are the key"
    );
    assert!(!contains(&file, PASSWORD.as_bytes()));

    said.push(Done::Asserted {
        ticket: 1,
        answer: asserted(&mut w, &heard, 1),
    });
    // A wrong password, a name that is taken, a service that is away.
    w.enter(false, HOST, "ada", "inte rätt lösenord".to_string());
    said.push(next(&mut w, &heard));
    w.enter(true, HOST, "ada", PASSWORD.to_string());
    said.push(next(&mut w, &heard));
    *world.down.lock().unwrap() = true;
    w.enter(false, HOST, "ada", PASSWORD.to_string());
    said.push(next(&mut w, &heard));
    *world.down.lock().unwrap() = false;
    // The last day of the certificate: renewed on the way, kept anew.
    world.now.store(
        NOW + Limits::default().cert_s - RENEW_AHEAD_S + 5,
        Ordering::SeqCst,
    );
    said.push(Done::Asserted {
        ticket: 2,
        answer: asserted(&mut w, &heard, 2),
    });
    let renewed = std::fs::read(keep.path()).unwrap();
    assert_ne!(renewed, file, "the new certificate is kept");
    assert_eq!(renewed[at..at + 32], seed[..], "the same key");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(keep.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "its owner's alone after a renewal");
    }
    w.leave();
    said.push(next(&mut w, &heard));
    assert_eq!(said.last(), Some(&Done::Who(None)));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing kept");

    assert_eq!(said.len(), 8);
    for done in &said {
        let text = format!("{done:?}");
        assert!(!text.contains(&crate::hex(&seed)), "{text}");
        assert!(!text.contains(PASSWORD), "{text}");
        let Done::Asserted {
            answer: Ok(bytes), ..
        } = done
        else {
            continue;
        };
        assert!(!contains(bytes, &seed) && !contains(bytes, PASSWORD.as_bytes()));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.3: a request that the wallet is given while it works on a
/// login is answered, in its turn, and for the account that was logged
/// in when its turn came: the jobs are done one after another and none
/// is lost. An origin longer than a server takes is a no, not a fault.
#[test]
fn review_0069_every_job_is_answered_in_its_turn() {
    let dir = scratch("turn");
    let keep = Keep::at(dir.join("identity"));
    let world = World::new();
    let (mut w, heard) = wallet(&world, &keep);
    next(&mut w, &heard);
    // Asked before anybody is logged in, then a login, then asked again.
    assert!(w.assert(1, ORIGIN, b"q".to_vec()));
    w.enter(true, HOST, "ada", PASSWORD.to_string());
    assert!(w.assert(2, ORIGIN, b"q".to_vec()));
    assert!(w.assert(3, &format!("vy://{}", "a".repeat(300)), b"q".to_vec()));
    w.leave();
    assert!(w.assert(4, ORIGIN, b"q".to_vec()));
    let mut got = Vec::new();
    for _ in 0..6 {
        got.push(match next(&mut w, &heard) {
            Done::Asserted { ticket, answer } => format!("{ticket}:{}", answer.is_ok()),
            Done::Who(who) => format!("who:{}", who.is_some()),
            Done::Refused(why) => why,
        });
    }
    assert_eq!(
        got,
        [
            "1:false",
            "who:true",
            "2:true",
            "3:false",
            "who:false",
            "4:false"
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 7. `keep` says it and the wallet's own comment says it: a
/// file that is there and is not an identity is an error and not
/// nobody, for "a client that took it for nobody would write a new
/// identity over it". The wallet takes it for nobody, and the next
/// login writes a new identity over it. The file may be an identity a
/// newer client wrote, or one a disk gave back wrong: the user is shown
/// "logga in", does, and it is gone.
#[test]
#[ignore = "granskning 0069, fynd 7: en identitetsfil som inte går att läsa skrivs över av nästa inloggning"]
fn review_0069_a_file_that_is_no_identity_is_not_written_over_by_a_login() {
    let dir = scratch("over");
    let keep = Keep::at(dir.join("identity"));
    std::fs::create_dir_all(&dir).unwrap();
    let theirs = b"VYI2 an identity as a later client keeps it".to_vec();
    std::fs::write(keep.path(), &theirs).unwrap();
    let world = World::new();
    let (mut w, heard) = wallet(&world, &keep);
    assert_eq!(next(&mut w, &heard), Done::Who(None));
    w.enter(true, HOST, "ada", PASSWORD.to_string());
    next(&mut w, &heard);
    assert!(
        std::fs::read(keep.path()).unwrap() == theirs,
        "the login wrote a new identity over the file that was not one of this client's"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 8. In the last day of a certificate every request for an
/// assertion asks the service for a new one first, and when the service
/// does not answer, the next request asks again: nothing remembers that
/// it was just tried. Each try is a connection the wallet's one thread
/// waits out while every other page's request and every login wait
/// behind it, and a page with a yes may ask 30 times a minute and start
/// over by loading itself again.
#[test]
#[ignore = "granskning 0069, fynd 8: en tjänst som inte svarar frågas på nytt vid varje begäran"]
fn review_0069_a_service_that_is_away_is_not_asked_at_every_request() {
    let dir = scratch("away");
    let keep = Keep::at(dir.join("identity"));
    let world = World::new();
    let (mut w, heard) = wallet(&world, &keep);
    next(&mut w, &heard);
    w.enter(true, HOST, "ada", PASSWORD.to_string());
    next(&mut w, &heard);
    world.now.store(
        NOW + Limits::default().cert_s - RENEW_AHEAD_S + 5,
        Ordering::SeqCst,
    );
    *world.down.lock().unwrap() = true;
    let before = world.asked.load(Ordering::SeqCst);
    for ticket in 1..=10 {
        assert!(
            asserted(&mut w, &heard, ticket).is_ok(),
            "the certificate still holds"
        );
    }
    let tries = world.asked.load(Ordering::SeqCst) - before;
    assert!(
        tries <= 1,
        "ten requests within a second made {tries} tries to reach a service that is away"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 9. SPEC-G.2.3 gives a page `E_DENIED` when the user said no,
/// took the yes back or logged out, or the client could not ask, and
/// `E_NET` when the certificate had run out and the service could not
/// be reached. A service that is reached and gives no new certificate
/// (the account was removed, or the service answers with a fault) is
/// neither, and the wallet makes it `E_DENIED`: the page is told what
/// it is told when the user says no, and the client goes on showing the
/// user as logged in to an account that gets no assertion any more.
#[test]
#[ignore = "granskning 0069, fynd 9: ett certifikat som tjänsten inte förnyar blir användarens nej"]
fn review_0069_a_renewal_the_service_refuses_is_not_the_users_no() {
    let dir = scratch("refused");
    let keep = Keep::at(dir.join("identity"));
    let world = World::new();
    let (mut w, heard) = wallet(&world, &keep);
    next(&mut w, &heard);
    w.enter(true, HOST, "ada", PASSWORD.to_string());
    next(&mut w, &heard);
    // The account is removed at the service, from another computer.
    let ada = keep.load().unwrap().unwrap();
    client::delete(&mut *(world.connect())(HOST), &ada).unwrap();
    world
        .now
        .store(NOW + Limits::default().cert_s + 60, Ordering::SeqCst);
    let answer = asserted(&mut w, &heard, 1);
    assert!(answer.is_err(), "no certificate, no assertion");
    assert_ne!(
        answer,
        Err(Unsigned::Denied),
        "the page is told that the user said no"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
