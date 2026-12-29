//! What is kept, against the mock's storage, and the copy under an account
//! against the service's own rules done by hand.

use super::*;
use crate::mock;
use crate::wire;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
struct Home {
    gold: u32,
    name: String,
    /// Came with form 2.
    hats: Vec<u8>,
}
wire!(struct Home { gold, name, hats });

fn from_1(bytes: &[u8]) -> Option<Home> {
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Old {
        gold: u16,
        name: String,
    }
    wire!(struct Old { gold, name });
    let old = Old::from_bytes(bytes)?;
    Some(Home {
        gold: old.gold.into(),
        name: old.name,
        hats: Vec::new(),
    })
}

const FIRST: [u8; 11] = [b'V', b'k', 1, 0, 44, 1, 3, 0, 0xC3, 0x85, b'k'];
const SAVES: Saves<Home> = Saves::new("home", 2, &[(1, from_1)]);

fn home(gold: u32) -> Home {
    Home {
        gold,
        name: "Åk".into(),
        hats: std::vec![3, 1],
    }
}

fn begins() {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.storage = true;
        h.caps.identity = true;
    });
}

#[test]
fn what_is_kept_is_found_again_in_every_form() {
    begins();
    assert_eq!(SAVES.load(), (Home::default(), Loaded::New));
    SAVES.save(&home(7)).unwrap();
    assert_eq!(SAVES.load(), (home(7), Loaded::Found));
    // The first page's bytes are read for ever.
    let old = SAVES.read(&FIRST).unwrap();
    assert_eq!((old.gold, old.name.as_str()), (300, "Åk"));
    // Half of it, more than all of it, and something else's are none.
    let bytes = SAVES.bytes(&home(7));
    assert_eq!(SAVES.read(&bytes[..bytes.len() - 1]), None);
    assert_eq!(SAVES.read(&[&bytes[..], &[0]].concat()), None);
    assert_eq!(SAVES.read(b"{}"), None);
}

#[test]
fn what_cannot_be_read_is_laid_aside_and_taken_up_again() {
    begins();
    const NEXT: Saves<Home> = Saves::new("home", 3, &[(2, Home::from_bytes_of)]);
    NEXT.save(&home(900)).unwrap();
    // An older page: it begins anew, and nothing is lost.
    let (new, how) = SAVES.load();
    assert_eq!(new, Home::default());
    let Loaded::LaidAside(name) = how else {
        panic!("{how:?}")
    };
    assert!(SAVES.aside().is_empty(), "this page cannot read it");
    SAVES.save(&home(1)).unwrap();
    // The newer one finds both.
    assert_eq!(NEXT.load(), (home(1), Loaded::Found));
    assert_eq!(NEXT.aside(), [(name.clone(), home(900))]);
    // And takes it up by itself when there is no other.
    state_delete("home").unwrap();
    assert_eq!(NEXT.load(), (home(900), Loaded::Found));
    assert!(NEXT.aside().is_empty() && get("home").is_some());
}

impl Home {
    fn from_bytes_of(bytes: &[u8]) -> Option<Home> {
        Home::from_bytes(bytes)
    }
}

#[test]
fn nothing_that_lies_aside_is_written_over() {
    begins();
    let spoiled = |k: u8| std::vec![k; 9_000];
    for k in 0..6 {
        state_put("home", &spoiled(k)).unwrap();
        let how = SAVES.load().1;
        assert_eq!(matches!(how, Loaded::LaidAside(_)), k < 4, "{k} {how:?}");
        // The fifth has no place, and stays where it is: nothing is kept.
        assert_eq!(how == Loaded::Stays, k >= 4);
        assert_eq!(SAVES.save(&home(1)).is_ok(), k < 4);
        assert_eq!(get("home") == Some(spoiled(k)), k >= 4);
        if k < 4 {
            state_put("home", &spoiled(k)).unwrap();
        } else {
            mock::with(|h| h.state.remove(&b"home"[..]));
            state_put("home", &spoiled(k)).unwrap();
        }
        // The same again takes no other place.
        assert_eq!(SAVES.load().1, how);
    }
    for k in 0..4 {
        assert_eq!(get(&SAVES.aside_name(k)), Some(spoiled(k as u8)));
    }
}

#[test]
fn nothing_is_thrown_away_without_asking() {
    use Which::*;
    for (here, there, last, want) in [
        (1, 1, 0, Same),
        (0, 0, 0, Same),
        (2, 1, 1, Here),
        (1, 2, 1, There),
        (2, 0, 0, Here),
        (0, 2, 0, There),
        (2, 3, 1, Asks),
        (2, 3, 0, Asks),
        // It was taken away there: what is here is what there is.
        (1, 0, 1, Here),
    ] {
        assert_eq!(which(here, there, last), want, "{here} {there} {last}");
    }
    assert!(mark(b"") != 0 && mark(b"a") != mark(b"b"));
}

/// The service: what it has, and how many times it has been saved.
#[derive(Default)]
struct Service {
    kept: Vec<u8>,
    saved: u32,
    /// How many had been saved as each ticket was given.
    opened: BTreeMap<u8, u32>,
    parts: Vec<u8>,
    refuses: Option<i32>,
    says_no: bool,
}

impl Service {
    fn answers(&mut self, shelf: &mut Shelf) {
        for _ in 0..12 {
            let asked: Vec<(i32, String, Vec<u8>)> = mock::with(|h| {
                let new = h.fetches.iter().filter(|f| f.answer.is_none());
                new.map(|f| (f.id, f.url.clone(), f.body.clone())).collect()
            });
            for (id, url, body) in asked {
                let (status, said) = match self.refuses {
                    Some(status) => (status, Vec::new()),
                    None => self.does(url.rsplit('/').next().unwrap(), &body),
                };
                mock::with(|h| h.answer_fetch(id, said));
                let done = Event::FetchDone {
                    request: id,
                    status,
                    bytes: 0,
                };
                assert!(shelf.event(&SAVES, &done));
            }
            if let State::Signs(request, nonce) = shelf.state.clone() {
                assert_eq!(nonce, [7; NONCE]);
                let assertion: Result<&[u8], VyError> = if self.says_no {
                    Err(VyError::Denied)
                } else {
                    Ok(b"signed")
                };
                mock::with(|h| h.id_waiting = false);
                assert!(shelf.event(&SAVES, &Event::IdSigned { request, assertion }));
            }
        }
    }

    fn does(&mut self, what: &str, body: &[u8]) -> (i32, Vec<u8>) {
        match what {
            "nonce" => {
                assert_eq!(body, [1]);
                (200, [&[1u8][..], &[7; NONCE]].concat())
            }
            "open" => {
                assert_eq!(body, [&[1u8][..], &[7; NONCE], b"signed"].concat());
                let nr = self.opened.len() as u8 + 1;
                self.opened.insert(nr, self.saved);
                let long = (self.kept.len() as u16).to_le_bytes();
                (200, [&[1u8][..], &[nr; TICKET], &long, &self.kept].concat())
            }
            "part" => {
                let (nr, part, of) = (body[1], body[33], body[34]);
                assert!(body.len() <= 1024 && body[0] == 1 && body[1..33] == [nr; TICKET]);
                if self.opened[&nr] != self.saved {
                    return (412, Vec::new());
                }
                if part == 0 {
                    self.parts.clear();
                }
                assert_eq!(self.parts.len(), usize::from(part) * PART);
                self.parts.extend_from_slice(&body[35..]);
                if part + 1 == of {
                    self.kept = core::mem::take(&mut self.parts);
                    self.saved += 1;
                    self.opened.insert(nr, self.saved);
                }
                (200, Vec::new())
            }
            other => panic!("{other}"),
        }
    }

    /// Ten seconds of frames; what the page was told.
    fn runs(&mut self, shelf: &mut Shelf, home: &mut Home) -> Vec<Tells<Home>> {
        let mut told = Vec::new();
        for _ in 0..600 {
            told.extend(shelf.frame(&SAVES, home, 17));
            self.answers(shelf);
        }
        told
    }
}

#[test]
fn it_goes_with_the_account_from_one_computer_to_another() {
    begins();
    let mut service = Service::default();
    let mut one = Shelf::new("game");
    assert!(!one.has_been(&SAVES));
    one.begins(&SAVES);
    // One who has done nothing leaves nothing.
    let mut here = Home::default();
    assert!(service.runs(&mut one, &mut here).is_empty() && one.is_open());
    assert_eq!(service.saved, 0);
    // More than a part of it.
    here = home(5);
    here.hats = (0..5_000).map(|k| k as u8).collect();
    assert!(service.runs(&mut one, &mut here).is_empty());
    assert_eq!(
        (service.kept.clone(), service.saved),
        (SAVES.bytes(&here), 1)
    );
    assert!(service.runs(&mut one, &mut here).is_empty() && service.saved == 1);
    assert!(one.has_been(&SAVES));

    // Another computer, with nothing of its own.
    begins();
    let mut two = Shelf::new("game");
    let mut there = Home::default();
    two.begins(&SAVES);
    assert_eq!(service.runs(&mut two, &mut there), [Tells::Took]);
    assert_eq!((&there, SAVES.load().0), (&here, here.clone()));
    // It goes on there; and the first, still open, sees that before it saves.
    there.gold = 6;
    service.runs(&mut two, &mut there);
    assert_eq!(service.saved, 2);
    here.gold = 50;
    let told = service.runs(&mut one, &mut here);
    assert_eq!(
        told,
        [Tells::Two {
            there: there.clone()
        }]
    );
    assert_eq!(
        (service.saved, here.gold),
        (2, 50),
        "nothing until it is told"
    );
    one.chooses(true);
    assert!(service.runs(&mut one, &mut here).is_empty());
    assert_eq!(service.kept, SAVES.bytes(&here));
    // The second has done nothing since: it takes what is new next time.
    let mut two = Shelf::new("game");
    mock::with(|h| h.caps.storage = true);
    two.begins(&SAVES);
    two.last = mark(&SAVES.bytes(&there));
    assert_eq!(service.runs(&mut two, &mut there), [Tells::Took]);
    assert_eq!(there, here);
}

/// The client signs one thing at a time: it waits for its turn.
#[test]
fn it_waits_while_something_else_is_signed() {
    begins();
    mock::with(|h| h.id_waiting = true);
    let mut service = Service::default();
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    let mut here = home(3);
    assert!(service.runs(&mut shelf, &mut here).is_empty() && !shelf.is_open());
    mock::with(|h| h.id_waiting = false);
    assert!(service.runs(&mut shelf, &mut here).is_empty() && shelf.is_open());
}

#[test]
fn a_new_form_is_not_taken_for_something_done() {
    begins();
    let mut service = Service {
        kept: FIRST.to_vec(),
        ..Service::default()
    };
    // This computer has the same, and has read it into the form of now.
    state_put("home", &FIRST).unwrap();
    let (mut here, _) = SAVES.load();
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    assert!(
        service.runs(&mut shelf, &mut here).is_empty(),
        "asks for nothing"
    );
    assert_eq!(here.gold, 300);
}

#[test]
fn a_page_older_than_what_lies_there_writes_nothing_over_it() {
    begins();
    let newer = [&b"Vk"[..], &[9, 0], b"what it is nobody knows"].concat();
    let mut service = Service {
        kept: newer.clone(),
        ..Service::default()
    };
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    let mut here = home(3);
    let told = service.runs(&mut shelf, &mut here);
    assert_eq!(told, [Tells::Not(Why::Newer)]);
    assert_eq!((service.kept, here), (newer, home(3)));
}

#[test]
fn it_says_why_it_does_not_go_and_tries_again_when_nothing_answers() {
    for (refuses, says_no, why) in [
        (Some(404), false, Some(Why::NoShelf)),
        (None, true, Some(Why::NoId)),
        (Some(-3), false, None),
        (Some(503), false, None),
    ] {
        begins();
        let mut service = Service {
            refuses,
            says_no,
            ..Service::default()
        };
        let mut shelf = Shelf::new("game");
        shelf.begins(&SAVES);
        let mut here = home(3);
        let told = service.runs(&mut shelf, &mut here);
        assert_eq!(told, why.map(Tells::Not).into_iter().collect::<Vec<_>>());
        // The site is back.
        service.refuses = None;
        service.says_no = false;
        for _ in 0..4 {
            service.runs(&mut shelf, &mut here);
        }
        assert_eq!(service.saved, u32::from(why.is_none()), "{refuses:?}");
    }
    // Without `net` it says so at once, and more than the service takes too.
    begins();
    mock::with(|h| h.caps.net = false);
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    let mut here = home(3);
    assert_eq!(
        shelf.frame(&SAVES, &mut here, 17),
        Some(Tells::Not(Why::NoShelf))
    );
    begins();
    let mut service = Service::default();
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    here.hats = std::vec![1; 40_000];
    let told = service.runs(&mut shelf, &mut here);
    assert_eq!(told, [Tells::Not(Why::TooLarge)]);
}

/// The player was in a newer page, then in an older one, and is back: what had
/// been done most goes on, and the other is not thrown away.
#[test]
fn one_that_was_laid_aside_goes_on_when_more_is_done_in_it() {
    begins();
    let further = |a: &Home, b: &Home| a.gold > b.gold;
    const OLDER: Saves<Home> = Saves::new("home", 1, &[]);
    SAVES.save(&home(900)).unwrap();
    // The older page cannot read it, and begins anew.
    assert!(matches!(OLDER.load().1, Loaded::LaidAside(_)));
    SAVES.save(&home(12)).unwrap();
    let (now, how) = SAVES.load();
    assert_eq!((now.gold, how), (12, Loaded::Found));
    let on = SAVES.takes_up(&now, further).unwrap();
    assert_eq!(on, home(900));
    assert_eq!(SAVES.load().0, home(900));
    let left: Vec<u32> = SAVES.aside().iter().map(|a| a.1.gold).collect();
    assert_eq!(left, [12]);
    // And it does not go to and fro.
    assert_eq!(SAVES.takes_up(&on, further), None);
}

/// To and fro between a newer page and an older one, as when a release is
/// taken back or a page lies in a cache: what was done is there every time.
#[test]
fn many_changes_of_page_hide_nothing() {
    begins();
    const OLDER: Saves<Home> = Saves::new("home", 1, &[]);
    let further = |a: &Home, b: &Home| a.gold > b.gold;
    let mut had = home(900);
    SAVES.save(&had).unwrap();
    for k in 0..12 {
        match OLDER.load().1 {
            Loaded::LaidAside(_) => {
                // Now and then something is done in the older one too, and the
                // newer page reads its form.
                let new = if k % 3 == 0 { home(k) } else { Home::default() };
                state_put("home", &SAVES.bytes(&new)).unwrap();
                let (now, _) = SAVES.load();
                assert_eq!(SAVES.takes_up(&now, further), Some(had.clone()), "{k}");
            }
            // All places are taken: the older one keeps nothing.
            Loaded::Stays => {
                assert_eq!(OLDER.save(&home(k)), Err(VyError::Quota));
            }
            how => panic!("{k} {how:?}"),
        }
        assert_eq!(SAVES.load(), (had.clone(), Loaded::Found), "{k}");
        had.gold += 1;
        SAVES.save(&had).unwrap();
    }
}

/// The storage is full: what is newer under the account is not written over
/// by what is older here the next time.
#[test]
fn a_full_storage_does_not_put_the_old_in_place_of_the_new() {
    begins();
    let mut service = Service::default();
    let mut shelf = Shelf::new("game");
    let mut here = home(5);
    SAVES.save(&here).unwrap();
    shelf.begins(&SAVES);
    service.runs(&mut shelf, &mut here);
    assert_eq!(service.saved, 1);
    // From here on nothing more has room but what is as small as before.
    let used = mock::with(|h| {
        h.state
            .iter()
            .map(|(k, v)| k.len() + v.len())
            .sum::<usize>()
    });
    mock::with(|h| h.state_quota = Some(used));
    here = home(900);
    here.hats = std::vec![1; 400];
    service.runs(&mut shelf, &mut here);
    assert_eq!(service.kept, SAVES.bytes(&here));
    assert_eq!(SAVES.load().0, home(5));
    // The next visit: here lies the old one, and there the new.
    let (mut now, _) = SAVES.load();
    let mut again = Shelf::new("game");
    again.begins(&SAVES);
    let told = service.runs(&mut again, &mut now);
    assert_eq!((told, &now), (std::vec![Tells::Took], &here));
    assert_eq!(service.kept, SAVES.bytes(&here));
    // And another that takes it, with no room for it, and is shut.
    let (mut now, _) = SAVES.load();
    assert_eq!(now, home(5));
    let mut third = Shelf::new("game");
    third.begins(&SAVES);
    service.runs(&mut third, &mut now);
    assert_eq!(service.kept, SAVES.bytes(&here));
}

/// The page has got a new form, and only the other computer has gone on.
#[test]
fn a_new_form_asks_nothing_of_one_who_has_done_nothing_here() {
    begins();
    let then = mark(&FIRST);
    state_put("home", &FIRST).unwrap();
    state_put("home.last", &then.to_le_bytes()).unwrap();
    let (mut here, _) = SAVES.load();
    let mut service = Service {
        kept: SAVES.bytes(&home(901)),
        ..Service::default()
    };
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    assert_eq!(service.runs(&mut shelf, &mut here), [Tells::Took]);
    assert_eq!(here, home(901));
    // And the other way about: only here, and there the form of then.
    begins();
    state_put("home.last", &then.to_le_bytes()).unwrap();
    let mut here = home(301);
    SAVES.save(&here).unwrap();
    let mut service = Service {
        kept: FIRST.to_vec(),
        ..Service::default()
    };
    let mut shelf = Shelf::new("game");
    shelf.begins(&SAVES);
    assert!(service.runs(&mut shelf, &mut here).is_empty());
    assert_eq!(service.kept, SAVES.bytes(&home(301)));
}
