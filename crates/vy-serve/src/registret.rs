//! What pages there have ever been: the register (`docs/registret/README.md`).
//!
//! The site knows of a page when it is one of its own, when somebody builds
//! it here, when somebody publishes it here, and when the owner writes in
//! one that lives on another server. All of it is one line in a file beside
//! the users' pages, and a line stays when the page goes: it says so then.
//! Nobody's visits are in it, and no client tells the site what it opens.
//!
//! The owner's accounts (`VY_SIDOR_OWNERS`) see it, at [`ALLA_PAGE`]; nobody
//! else does. What is published here can be opened by anyone who has its
//! address, but a list of all of it is another thing than an address.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// The page the owner sees it on.
pub const ALLA_PAGE: &str = "/alla";
/// The file, in the directory of the users' pages.
const FILE: &str = "registret.txt";
/// The most lines, and the most of them that are one account's. The ones
/// that were built and never published go first, and then the ones that are
/// gone.
const MOST: usize = 20_000;
const EACH: usize = 500;
/// The most characters of a title and of an address.
const TITLE: usize = 120;
const PLACE: usize = 255;

/// How the site knows of a page. A later one is worth more than an earlier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum How {
    /// Built here, and not published.
    Built,
    /// On another server.
    Elsewhere,
    /// Published here by an account.
    Published,
    /// The site's own.
    Site,
}

impl How {
    const ALL: [(How, &'static str); 4] = [
        (How::Built, "byggd"),
        (How::Elsewhere, "annanstans"),
        (How::Published, "utlagd"),
        (How::Site, "sajtens"),
    ];

    pub(crate) fn word(self) -> &'static str {
        let named = Self::ALL.iter().find(|(h, _)| *h == self);
        named.map_or("", |(_, w)| w)
    }

    fn of(word: &str) -> Option<How> {
        Self::ALL.iter().find(|(_, w)| *w == word).map(|(h, _)| *h)
    }
}

/// A page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) how: How,
    pub(crate) title: String,
    /// The account's name, and nothing for one without.
    pub(crate) who: String,
    /// When it was first seen and last, in seconds since 1970.
    pub(crate) first: u64,
    pub(crate) last: u64,
    /// How many times it has been built or published.
    pub(crate) times: u32,
    /// It is not there any more.
    pub(crate) gone: bool,
}

#[derive(Default)]
struct Kept {
    path: PathBuf,
    /// By the address: `<host>/<page>`, or `~<label>/<page>` for an account's.
    all: BTreeMap<String, Entry>,
}

/// The register; nothing until it is opened.
#[derive(Default)]
pub(crate) struct Registret(Mutex<Option<Kept>>);

/// Whether `c` is seen, and leaves the letters round it where they are.
fn seen(c: char) -> bool {
    let turns_or_hides = matches!(c,
        '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}');
    !c.is_control() && !turns_or_hides
}

/// Without what would break a line or a page or make one look like another,
/// and no longer than `most`.
fn tidy(text: &str, most: usize) -> String {
    let kept = text.chars().filter(|c| seen(*c));
    kept.take(most).collect::<String>().trim().to_string()
}

/// Where a page that is only built has its line: under the address its name
/// would give it at the account of `label`.
pub(crate) fn built_at(label: &str, title: &str) -> String {
    let name: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("~{label}/{}", name.trim_matches('-'))
}

/// Where a page is, as the register has it, out of an address somebody
/// wrote: `vy://host/page`, or the web view's `https://host/webb/page`.
pub(crate) fn place_of(address: &str) -> Option<String> {
    let rest = address.trim().split(['?', '#']).next()?;
    let (scheme, rest) = rest.split_once("://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = match scheme {
        "vy" => path,
        "https" => path.strip_prefix("webb/").unwrap_or(path),
        _ => return None,
    };
    let host = host.to_ascii_lowercase();
    let name = host.split(':').next().unwrap_or("");
    let letters = |t: &str, more: &str| {
        t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || more.as_bytes().contains(&b))
    };
    let holds = name.contains('.')
        && !name.starts_with('.')
        && letters(&host, "-.:")
        && letters(path, "-_~/")
        && host.len() + path.len() < PLACE;
    holds.then(|| format!("{host}/{}", path.trim_matches('/')))
}

fn line(at: &str, e: &Entry) -> String {
    let hex = |t: &str| vy_manifest::hex(t.as_bytes());
    let gone = u8::from(e.gone);
    // The last one ends with a letter, so that an empty title is a field too.
    format!(
        "{} {} {} {} {gone} {} t{} w{}\n",
        e.how.word(),
        e.first,
        e.last,
        e.times,
        hex(at),
        hex(&e.title),
        hex(&e.who),
    )
}

fn read_line(line: &str) -> Option<(String, Entry)> {
    let text = |hex: &str| -> Option<String> {
        let all: Option<Vec<u8>> = hex
            .as_bytes()
            .chunks(2)
            .map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
            .collect();
        String::from_utf8(all?).ok()
    };
    let mut f = line.split(' ');
    let how = How::of(f.next()?)?;
    let (first, last) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?);
    let (times, gone) = (f.next()?.parse().ok()?, f.next()? == "1");
    let at = text(f.next()?)?;
    let title = text(f.next()?.strip_prefix('t')?)?;
    let who = text(f.next()?.strip_prefix('w')?)?;
    let entry = Entry {
        how,
        title,
        who,
        first,
        last,
        times,
        gone,
    };
    (!at.is_empty()).then_some((at, entry))
}

impl Kept {
    /// Whole, or not at all: written beside and moved into its place. One
    /// that cannot be written is said once a time, and nothing else stops.
    fn write(&self) {
        let text: String = self.all.iter().map(|(at, e)| line(at, e)).collect();
        let tmp = self.path.with_extension("tmp");
        let written = std::fs::File::create(&tmp).and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            // On the disk before it takes the place of the last one.
            f.sync_all()?;
            std::fs::rename(&tmp, &self.path)
        });
        if let Err(e) = written {
            eprintln!("registret: {}: {e}", self.path.display());
        }
    }

    /// The line that is missed the least of those that begin with `of`: the
    /// oldest that was only built, or else the oldest that is gone.
    fn least(&self, of: &str) -> Option<String> {
        let lines = self.all.range(of.to_string()..);
        let lines = lines.take_while(|(at, _)| at.starts_with(of));
        lines
            .filter(|(_, e)| e.how == How::Built || e.how == How::Published && e.gone)
            .min_by_key(|(_, e)| (e.how != How::Built, e.last))
            .map(|(at, _)| at.clone())
    }

    /// Room for one more, `at` its address: nobody's pages take the place of
    /// another's before their own.
    fn room(&mut self, at: &str) -> bool {
        let own = at.split_once('/').filter(|(own, _)| own.starts_with('~'));
        if let Some((label, _)) = own {
            let of = format!("{label}/");
            let lines = self.all.range(of.clone()..);
            if lines.take_while(|(at, _)| at.starts_with(&of)).count() >= EACH {
                let least = self.least(&of);
                return least.is_some_and(|at| self.all.remove(&at).is_some());
            }
        }
        if self.all.len() < MOST {
            return true;
        }
        let least = self.least("~");
        least.is_some_and(|at| self.all.remove(&at).is_some())
    }
}

impl Registret {
    fn kept(&self) -> MutexGuard<'_, Option<Kept>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keep it in `dir`, with what is there already. A line that cannot be
    /// read is left out, and said; a file that cannot is never written over.
    pub(crate) fn open(&self, dir: &Path) {
        let path = dir.join(FILE);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                eprintln!("registret: {}: {e}: nothing is kept", path.display());
                return;
            }
        };
        let mut all = BTreeMap::new();
        let mut broken = 0;
        for l in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            match std::str::from_utf8(l).ok().and_then(read_line) {
                Some((at, e)) => drop(all.insert(at, e)),
                None => broken += 1,
            }
        }
        if broken > 0 {
            // As it was, beside the one that is written from now on.
            let aside = path.with_extension("trasig");
            let kept = std::fs::copy(&path, &aside).map(|_| aside);
            eprintln!("registret: {broken} lines could not be read; the file as it was: {kept:?}");
        }
        *self.kept() = Some(Kept { path, all });
    }

    /// Whether it takes no more, but for what it can leave out.
    pub(crate) fn full(&self) -> bool {
        self.kept().as_ref().is_some_and(|k| k.all.len() >= MOST)
    }

    /// The accounts that are, by their labels: the lines of one that is not
    /// go. A line may have been left behind when the disk was full, or while
    /// the site had the account blocked.
    pub(crate) fn accounts(&self, labels: &BTreeSet<String>) {
        let mut guard = self.kept();
        let Some(kept) = guard.as_mut() else {
            return;
        };
        let had = kept.all.len();
        kept.all.retain(|at, _| {
            let own = at.strip_prefix('~').and_then(|a| a.split_once('/'));
            own.is_none_or(|(label, _)| labels.contains(label))
        });
        if kept.all.len() != had {
            kept.write();
        }
    }

    /// What was built with the line `built` is published `at` another
    /// address: it is one page, and not one more that never came out.
    pub(crate) fn becomes(&self, built: &str, at: &str) {
        let mut guard = self.kept();
        let Some(kept) = guard.as_mut() else {
            return;
        };
        let only_built = |e: &Entry| e.how == How::Built;
        if built == at || !kept.all.get(built).is_some_and(only_built) {
            return;
        }
        if let Some(mut e) = kept.all.remove(built) {
            if let Some(there) = kept.all.get(at) {
                e.first = e.first.min(there.first);
                e.times = e.times.saturating_add(there.times);
                (e.how, e.gone) = (there.how, there.gone);
            }
            // Written with what is said of it next, or now if nothing is.
            kept.all.insert(at.to_string(), e);
            kept.write();
        }
    }

    /// A page was seen `at` its address, at `now` in seconds since 1970.
    /// `counts` when something was done with it: it was built or published.
    pub(crate) fn saw(
        &self,
        how: How,
        at: &str,
        (title, who): (&str, &str),
        counts: bool,
        now: u64,
    ) {
        let mut guard = self.kept();
        let Some(kept) = guard.as_mut() else {
            return;
        };
        let (at, title, who) = (tidy(at, PLACE), tidy(title, TITLE), tidy(who, TITLE));
        if at.is_empty() || !kept.all.contains_key(&at) && !kept.room(&at) {
            return;
        }
        let had = kept.all.get(&at).cloned();
        let e = kept.all.entry(at).or_insert_with(|| Entry {
            how,
            title: String::new(),
            who: String::new(),
            first: now,
            last: now,
            times: 0,
            gone: false,
        });
        // One that is out is not less so because it is built anew.
        if how >= e.how || e.gone {
            e.how = how;
        }
        if !title.is_empty() {
            e.title = title;
        }
        if !who.is_empty() {
            e.who = who;
        }
        if how != How::Built {
            e.gone = false;
        }
        if counts {
            (e.last, e.times) = (now, e.times.saturating_add(1));
        }
        if had.as_ref() != Some(&*e) {
            kept.write();
        }
    }

    /// The page `at` is gone, at `now`; its line stays.
    pub(crate) fn gone(&self, at: &str, now: u64) {
        let mut guard = self.kept();
        let Some(kept) = guard.as_mut() else {
            return;
        };
        if let Some(e) = kept.all.get_mut(at).filter(|e| !e.gone) {
            (e.gone, e.last) = (true, now);
            kept.write();
        }
    }

    /// Every page known as `how` whose address begins with `of` but those
    /// `there` is gone.
    pub(crate) fn only(&self, how: How, of: &str, there: &[String], now: u64) {
        let lost: Vec<String> = self
            .all()
            .into_iter()
            .filter(|(at, e)| e.how == how && !e.gone && at.starts_with(of) && !there.contains(at))
            .map(|(at, _)| at)
            .collect();
        for at in lost {
            self.gone(&at, now);
        }
    }

    /// The account of `label` is deleted: nothing here says that it was.
    pub(crate) fn forgets(&self, label: &str) {
        let of = format!("~{label}/");
        let mut guard = self.kept();
        let Some(kept) = guard.as_mut() else {
            return;
        };
        let had = kept.all.len();
        kept.all.retain(|at, _| !at.starts_with(&of));
        if kept.all.len() != had {
            kept.write();
        }
    }

    /// The owner takes out the line of a page on another server, or of one
    /// that is gone.
    pub(crate) fn strikes(&self, at: &str) -> bool {
        let mut guard = self.kept();
        let Some(kept) = guard.as_mut() else {
            return false;
        };
        let may = |e: &Entry| e.how == How::Elsewhere || e.gone;
        let there = kept.all.get(at).is_some_and(may);
        if there {
            kept.all.remove(at);
            kept.write();
        }
        there
    }

    /// All of it, the latest first.
    pub(crate) fn all(&self) -> Vec<(String, Entry)> {
        let guard = self.kept();
        let mut all: Vec<_> = guard
            .iter()
            .flat_map(|k| k.all.iter())
            .map(|(at, e)| (at.clone(), e.clone()))
            .collect();
        all.sort_by(|a, b| b.1.last.cmp(&a.1.last).then_with(|| a.0.cmp(&b.0)));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vy-registret-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_page_is_remembered_from_its_first_build_until_after_it_is_gone() {
        let d = dir("minns");
        let r = Registret::default();
        // Nothing before it is opened, and nothing breaks.
        r.saw(How::Built, "~ada/spel", ("Spel", "Ada"), true, 1);
        assert!(r.all().is_empty());
        r.open(&d);
        r.saw(
            How::Built,
            "~ada/spel",
            ("Räv i skogen", "Ada L"),
            true,
            100,
        );
        r.saw(
            How::Built,
            "~ada/spel",
            ("Räv i skogen 2", "Ada L"),
            true,
            200,
        );
        r.saw(
            How::Published,
            "~ada/spel",
            ("Räv i skogen 2", "Ada L"),
            true,
            300,
        );
        // Built again it is still out.
        r.saw(
            How::Built,
            "~ada/spel",
            ("Räv i skogen 3", "Ada L"),
            true,
            400,
        );
        r.saw(How::Site, "vy.example/arena", ("Arena", ""), false, 150);
        r.gone("~ada/spel", 500);
        r.gone("~ada/annat", 500);
        let want = Entry {
            how: How::Published,
            title: "Räv i skogen 3".into(),
            who: "Ada L".into(),
            first: 100,
            last: 500,
            times: 4,
            gone: true,
        };
        // And so after the server has started anew.
        let again = Registret::default();
        again.open(&d);
        let all = again.all();
        assert_eq!(all[0], ("~ada/spel".into(), want));
        assert_eq!((all.len(), all[1].1.times), (2, 0));
        again.saw(How::Published, "~ada/spel", ("", ""), true, 600);
        assert!(!again.all()[0].1.gone);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn what_a_page_is_called_cannot_break_a_line() {
        let d = dir("rader");
        let r = Registret::default();
        r.open(&d);
        let title = "En\nny rad \u{7}och <b>mer</b> ".repeat(20);
        r.saw(How::Elsewhere, "a.example/x", (&title, "w \n"), true, 1);
        let again = Registret::default();
        again.open(&d);
        assert_eq!(again.all(), r.all());
        let all = again.all();
        assert!(all[0].1.title.chars().count() <= TITLE && !all[0].1.title.contains('\n'));
        // A file with something else in it says nothing false.
        std::fs::write(d.join(FILE), "hej\nutlagd 1 2 3 0 zz t w\nutlagd 1 2\n").unwrap();
        again.open(&d);
        assert!(again.all().is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn only_a_line_for_another_server_can_be_struck() {
        let d = dir("stryk");
        let r = Registret::default();
        r.open(&d);
        r.saw(How::Elsewhere, "a.example/x", ("X", ""), true, 1);
        r.saw(How::Published, "~ada/x", ("X", "Ada"), true, 1);
        assert!(r.strikes("a.example/x"));
        assert!(!r.strikes("~ada/x") && !r.strikes("a.example/x"));
        assert_eq!(r.all().len(), 1);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_deleted_account_is_not_in_it() {
        let d = dir("glom");
        let r = Registret::default();
        r.open(&d);
        for page in ["a", "b", "c"] {
            let at = format!("~ada/{page}");
            r.saw(How::Published, &at, (page, "Ada"), true, 1);
        }
        r.saw(How::Published, "~ada-l/a", ("a", "Ada L"), true, 1);
        r.only(How::Published, "~ada/", &["~ada/b".into()], 9);
        let gone = r.all().iter().filter(|(_, e)| e.gone).count();
        assert_eq!(gone, 2);
        r.forgets("ada");
        let left = r.all();
        assert_eq!((left.len(), left[0].0.as_str()), (1, "~ada-l/a"));
        assert!(!std::fs::read_to_string(d.join(FILE))
            .unwrap()
            .contains(&vy_manifest::hex(b"~ada/")));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn an_address_is_read_as_people_paste_it() {
        for (said, at) in [
            ("vy://Spel.example/natt", "spel.example/natt"),
            (
                " https://spel.example/webb/natt?x=1#y ",
                "spel.example/natt",
            ),
            ("https://spel.example:8443/natt/", "spel.example:8443/natt"),
            ("https://spel.example", "spel.example/"),
        ] {
            assert_eq!(place_of(said).as_deref(), Some(at), "{said}");
        }
        for no in [
            "spel.example/x",
            "javascript://a.b/x",
            "https://a/x",
            "https://a.b/<x>",
            "",
        ] {
            assert_eq!(place_of(no), None, "{no}");
        }
    }

    #[test]
    fn it_does_not_grow_without_end() {
        let mut kept = Kept::default();
        let entry = |how, last| Entry {
            how,
            title: String::new(),
            who: String::new(),
            first: 0,
            last,
            times: 1,
            gone: false,
        };
        for k in 0..MOST {
            let how = if k % 2 == 0 {
                How::Built
            } else {
                How::Published
            };
            // Of many accounts.
            kept.all
                .insert(format!("~a{}/{k}", k % 100), entry(how, k as u64));
        }
        let len = kept.all.len();
        assert!(kept.room("vy.example/x") && kept.all.len() == len - 1);
        assert!(!kept.all.contains_key("~a0/0"));
        // Nothing left but what is out, and the owner's own lines.
        kept.all.retain(|_, e| e.how == How::Published);
        for k in kept.all.len()..MOST {
            let at = format!("b.example/{k}");
            kept.all.insert(at, entry(How::Elsewhere, 1));
        }
        assert!(!kept.room("vy.example/x"));
        kept.all.get_mut("~a1/1").unwrap().gone = true;
        assert!(kept.room("vy.example/x") && !kept.all.contains_key("~a1/1"));
    }

    /// One who publishes and removes again and again pushes nobody out.
    #[test]
    fn an_account_has_its_own_share() {
        let d = dir("andel");
        let r = Registret::default();
        r.open(&d);
        r.saw(How::Published, "~ada/spel", ("Spel", "Ada"), true, 1);
        for k in 0..EACH as u64 + 40 {
            let at = format!("~bo/{k}");
            r.saw(How::Published, &at, ("x", "Bo"), true, 2 + k);
            r.gone(&at, 2 + k);
        }
        let of = |who: &str| r.all().iter().filter(|(at, _)| at.starts_with(who)).count();
        assert_eq!((of("~bo/"), of("~ada/")), (EACH, 1));
        assert!(!r.full());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_broken_byte_costs_its_own_line_and_the_file_is_kept() {
        let d = dir("trasig");
        let r = Registret::default();
        r.open(&d);
        for k in 0..50 {
            r.saw(How::Published, &format!("~ada/{k}"), ("x", "Ada"), true, k);
        }
        let mut bytes = std::fs::read(d.join(FILE)).unwrap();
        bytes[3] = 0xFF;
        std::fs::write(d.join(FILE), &bytes).unwrap();
        let again = Registret::default();
        again.open(&d);
        assert_eq!(again.all().len(), 49);
        assert_eq!(std::fs::read(d.join("registret.trasig")).unwrap(), bytes);
        // One that cannot be read at all is left as it is.
        let _ = std::fs::remove_file(d.join(FILE));
        std::fs::create_dir(d.join(FILE)).unwrap();
        let none = Registret::default();
        none.open(&d);
        none.saw(How::Published, "~ada/x", ("x", "Ada"), true, 1);
        assert!(none.all().is_empty() && d.join(FILE).is_dir());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_page_built_under_one_name_and_published_under_another_is_one() {
        let d = dir("en");
        let r = Registret::default();
        r.open(&d);
        let built = built_at("ada", "Räv i skogen");
        assert_eq!(built, "~ada/r-v-i-skogen");
        let said = ("Räv i skogen", "Ada");
        r.saw(How::Built, &built, said, true, 5);
        r.becomes(&built, "~ada/rav");
        r.saw(How::Published, "~ada/rav", said, true, 9);
        let all = r.all();
        assert_eq!((all.len(), all[0].0.as_str()), (1, "~ada/rav"));
        assert_eq!((all[0].1.first, all[0].1.times), (5, 2));
        assert_eq!(all[0].1.how, How::Published);
        // What is out is never taken for a build.
        r.becomes("~ada/rav", "~ada/annat");
        assert_eq!(r.all()[0].0, "~ada/rav");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_lines_of_an_account_that_is_not_go_at_the_start() {
        let d = dir("konton");
        let r = Registret::default();
        r.open(&d);
        for at in ["~ada/x", "~bo/x", "a.example/x"] {
            r.saw(How::Published, at, ("X", ""), true, 1);
        }
        r.accounts(&BTreeSet::from(["ada".to_string()]));
        let left: Vec<String> = r.all().into_iter().map(|(at, _)| at).collect();
        assert_eq!(left, ["a.example/x", "~ada/x"]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_title_cannot_hide_or_turn_its_letters() {
        assert_eq!(
            tidy("Ban\u{200B}k\u{202E}en\u{E0041} \u{FEFF}", 99),
            "Banken"
        );
    }
}
