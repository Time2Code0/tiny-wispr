//! Loose matching of spoken phrases against a list of real names, such as a
//! Project's file names or skill names. Spaces, symbols and case are ignored,
//! a few letters may differ, a few more when the words sound alike. A match
//! always has the name's own spelling, so nothing is invented.

use std::collections::HashMap;

/// Phrases and names shorter than this, without spaces and symbols, never
/// match.
const MIN_LEN: usize = 3;

/// The names, indexed for repeated lookups.
#[derive(Debug, Clone, Default)]
pub struct Names<'a> {
    entries: Vec<Entry<'a>>,
    exact: HashMap<String, Vec<usize>>,
    by_len: HashMap<usize, Vec<usize>>,
}

#[derive(Debug, Clone)]
struct Entry<'a> {
    name: &'a str,
    key: Vec<char>,
    sounds: Vec<String>,
}

/// The names a phrase matched best, in the order they were given. They all
/// differ from the phrase by `distance` letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<'a> {
    pub names: Vec<&'a str>,
    pub distance: usize,
}

impl<'a> Names<'a> {
    /// Repeated names are kept once.
    pub fn new(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut index = Self::default();
        let mut seen = std::collections::HashSet::new();
        for name in names {
            let key = key(name);
            if key.chars().count() < MIN_LEN || !seen.insert(name) {
                continue;
            }
            let n = index.entries.len();
            let chars: Vec<char> = key.chars().collect();
            index.by_len.entry(chars.len()).or_default().push(n);
            index.exact.entry(key).or_default().push(n);
            index.entries.push(Entry {
                name,
                key: chars,
                sounds: name_words(name).iter().map(|w| soundex(w)).collect(),
            });
        }
        index
    }

    /// The names closest to `phrase`, or `None` when none is close enough.
    pub fn find(&self, phrase: &str) -> Option<Found<'a>> {
        let key = key(phrase);
        let chars: Vec<char> = key.chars().collect();
        if chars.len() < MIN_LEN {
            return None;
        }
        if let Some(exact) = self.exact.get(&key) {
            return Some(Found {
                names: exact.iter().map(|&n| self.entries[n].name).collect(),
                distance: 0,
            });
        }
        let sounds: Vec<String> = phrase_words(phrase).iter().map(|w| soundex(w)).collect();
        // The most any name allows: two letters, one more when it sounds alike.
        let most = 3;
        let mut best: Option<(usize, Vec<usize>)> = None;
        let lens = chars.len().saturating_sub(most)..=chars.len() + most;
        let mut candidates: Vec<usize> = lens
            .filter_map(|len| self.by_len.get(&len))
            .flatten()
            .copied()
            .collect();
        candidates.sort_unstable();
        for n in candidates {
            let entry = &self.entries[n];
            let mut limit = allowed(entry.key.len());
            if limit > 0 && entry.sounds == sounds {
                limit += 1;
            }
            let Some(distance) = distance_within(&chars, &entry.key, limit) else {
                continue;
            };
            match &mut best {
                Some((d, found)) if *d == distance => found.push(n),
                Some((d, _)) if *d < distance => {}
                _ => best = Some((distance, vec![n])),
            }
        }
        best.map(|(distance, found)| Found {
            names: found.iter().map(|&n| self.entries[n].name).collect(),
            distance,
        })
    }
}

/// How many letters may differ from a name whose key has `len` letters.
fn allowed(len: usize) -> usize {
    match len {
        0..5 => 0,
        5..10 => 1,
        _ => 2,
    }
}

/// Lowercase letters and digits only.
fn key(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn phrase_words(phrase: &str) -> Vec<String> {
    phrase
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The words in a name: split at symbols and where a lowercase letter meets
/// a capital, so `ipcTypes.ts` is ipc, types, ts.
fn name_words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if (!c.is_alphanumeric() || (prev_lower && c.is_uppercase())) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        }
        prev_lower = c.is_lowercase();
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// American Soundex: the first letter and three digits for the consonants
/// after it. Words without letters stay as they are.
fn soundex(word: &str) -> String {
    let code = |c: char| match c {
        'b' | 'f' | 'p' | 'v' => Some('1'),
        'c' | 'g' | 'j' | 'k' | 'q' | 's' | 'x' | 'z' => Some('2'),
        'd' | 't' => Some('3'),
        'l' => Some('4'),
        'm' | 'n' => Some('5'),
        'r' => Some('6'),
        _ => None,
    };
    let mut letters = word
        .chars()
        .flat_map(char::to_lowercase)
        .filter(char::is_ascii_lowercase);
    let Some(first) = letters.next() else {
        return word.to_owned();
    };
    let mut out: String = first.to_uppercase().collect();
    let mut last = code(first);
    for c in letters {
        if out.len() == 4 {
            break;
        }
        match code(c) {
            Some(digit) if last != Some(digit) => {
                out.push(digit);
                last = Some(digit);
            }
            Some(_) => {}
            // H and W don't separate letters with the same code; vowels do.
            None if c == 'h' || c == 'w' => {}
            None => last = None,
        }
    }
    while out.len() < 4 {
        out.push('0');
    }
    out
}

/// The edit distance between `a` and `b` if it is at most `limit`.
fn distance_within(a: &[char], b: &[char], limit: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut row = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        row[0] = i + 1;
        let mut lowest = row[0];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            row[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(row[j] + 1);
            lowest = lowest.min(row[j + 1]);
        }
        if lowest > limit {
            return None;
        }
        std::mem::swap(&mut prev, &mut row);
    }
    let distance = prev[b.len()];
    (distance <= limit).then_some(distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best<'a>(names: &'a [&'a str], phrase: &str) -> Vec<&'a str> {
        Names::new(names.iter().copied())
            .find(phrase)
            .map(|found| found.names)
            .unwrap_or_default()
    }

    #[test]
    fn matches_loosely_and_keeps_the_spelling() {
        let names = [
            "ipcTypes.ts",
            "code-review",
            "lib.rs",
            "README.md",
            "Dockerfile",
            "tw_core",
            "index.ts",
        ];
        let table: &[(&str, &[&str])] = &[
            ("ipc types.ts", &["ipcTypes.ts"]),
            ("IPC TYPES.TS", &["ipcTypes.ts"]),
            ("code review", &["code-review"]),
            ("code reviews", &["code-review"]),
            ("readme.md", &["README.md"]),
            ("lip.rs", &["lib.rs"]),
            ("docker file", &["Dockerfile"]),
            ("tw core", &["tw_core"]),
            // Too far from every name.
            ("code reviewers", &[]),
            ("index.tsx files", &[]),
            ("the ipc types.ts", &[]),
            // Too short for anything but an exact match.
            ("lib", &[]),
            ("ts", &[]),
            ("", &[]),
        ];
        for (phrase, expected) in table {
            assert_eq!(best(&names, phrase), *expected, "{phrase}");
        }
    }

    #[test]
    fn sounding_alike_allows_one_more_letter() {
        let names = ["smoke.rs"];
        // Two letters differ in a short name, but each word sounds the same.
        assert_eq!(best(&names, "smoak.rs"), ["smoke.rs"]);
        assert!(best(&names, "smile.rs").is_empty());
    }

    #[test]
    fn names_that_tie_are_all_returned() {
        let names = ["ipcTypes.ts", "ipc-types.ts", "ipc_types.rs"];
        assert_eq!(
            best(&names, "ipc types.ts"),
            ["ipcTypes.ts", "ipc-types.ts"]
        );
        let near = ["lid.rs", "lip.rs"];
        assert_eq!(best(&near, "lib.rs"), ["lid.rs", "lip.rs"]);
    }

    #[test]
    fn an_exact_name_beats_a_near_one() {
        let names = ["lid.rs", "lib.rs"];
        assert_eq!(best(&names, "lib.rs"), ["lib.rs"]);
        let found = Names::new(names).find("lib.rs").expect("found");
        assert_eq!(found.distance, 0);
    }

    #[test]
    fn soundex_codes() {
        let table = [
            ("robert", "R163"),
            ("rupert", "R163"),
            ("ashcraft", "A261"),
            ("tymczak", "T522"),
            ("pfister", "P236"),
            ("a", "A000"),
        ];
        for (word, code) in table {
            assert_eq!(soundex(word), code, "{word}");
        }
    }
}
