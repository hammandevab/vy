//! The user's search in the client's search box (SPEC-K.2.9): the page
//! learns only which letter the user steps to, and where in it.

use crate::Store;
use zeroize::Zeroizing;

/// A place a query was found: a letter and the bytes of the hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The letter's handle.
    pub letter: i32,
    /// Where the hit begins in the letter's text.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
}

/// A query, what it found and which hit the user is at.
#[derive(Default)]
pub struct Find {
    query: Zeroizing<String>,
    hits: Vec<Hit>,
    at: Option<usize>,
}

/// The hits of `query` in `text`, without regard to case, in order and
/// not overlapping.
fn hits_in(letter: i32, text: &str, query: &str) -> Vec<Hit> {
    let want: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut out = Vec::new();
    if want.is_empty() {
        return out;
    }
    let mut from = 0;
    for (start, _) in text.char_indices() {
        if start < from {
            continue;
        }
        let mut wanted = want.iter();
        let mut end = start;
        let mut matched = true;
        'chars: for (i, c) in text[start..].char_indices() {
            for lc in c.to_lowercase() {
                match wanted.next() {
                    Some(w) if *w == lc => {}
                    Some(_) => {
                        matched = false;
                        break 'chars;
                    }
                    None => break 'chars,
                }
            }
            end = start + i + c.len_utf8();
            if wanted.as_slice().is_empty() {
                break;
            }
        }
        if matched && wanted.as_slice().is_empty() && end > start {
            out.push(Hit { letter, start, end });
            from = end;
        }
    }
    out
}

impl Find {
    /// The query as the user has written it.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// A new query: the hits in every letter of `store`, none selected.
    pub fn set(&mut self, store: &Store, query: Zeroizing<String>) {
        self.hits = store
            .letters()
            .flat_map(|(h, text)| hits_in(h, text, &query))
            .collect();
        self.query = query;
        self.at = None;
    }

    /// The hit the user is at, if any.
    pub fn at(&self) -> Option<Hit> {
        self.at.map(|i| self.hits[i])
    }

    /// How many hits there are.
    pub fn count(&self) -> usize {
        self.hits.len()
    }

    /// The hits, for the one that draws them.
    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    /// Enter: the next hit, round to the first.
    pub fn next_hit(&mut self) -> Option<Hit> {
        if self.hits.is_empty() {
            return None;
        }
        let at = self.at.map_or(0, |i| (i + 1) % self.hits.len());
        self.at = Some(at);
        Some(self.hits[at])
    }

    /// Shift+Enter: the hit before, round to the last.
    pub fn previous_hit(&mut self) -> Option<Hit> {
        if self.hits.is_empty() {
            return None;
        }
        let n = self.hits.len();
        let at = self.at.map_or(n - 1, |i| (i + n - 1) % n);
        self.at = Some(at);
        Some(self.hits[at])
    }
}
