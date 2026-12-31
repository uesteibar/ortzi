//! The finder's rule of matching. Every term of the query has to match, in any order: as a chain
//! of word starts, in order, or as a plain substring. Accents and case do not count. The cases
//! are in `tests/core/finder_cases.json`.

use icu_normalizer::DecomposingNormalizerBorrowed;

// The scores. Only their differences matter.
/// Times the square of the length of a piece, so that one long piece beats two short ones.
const LETTER: i64 = 10;
/// A piece that ends where a word ends.
const WHOLE_WORD: i64 = 15;
const EXTRA_PIECE: i64 = 40;
/// For each word between a piece and the one before.
const SKIPPED_WORD: i64 = 10;
/// For each word before the first piece.
const LATER_WORD: i64 = 2;
/// A substring that starts in the middle of a word ranks under any chain of word starts.
const MID_WORD: i64 = 100;
/// For each text of a row before the one that matched.
const LATER_TEXT: i64 = 50;
/// Beyond this many words, farther is no worse.
const FAR: usize = 20;
/// A chain is looked for in this many words of a text; a substring anywhere in it.
const CHAIN_WORDS: usize = 64;

/// Where every term of a query matches a row. The greater is the better match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// At least one term is not in the title, only in the place or the preview.
    Elsewhere,
    /// Every term is in the title, at least one in the middle of a word.
    InTitle,
    /// Every term is in the title at the start of a word: a chain, or a piece that starts a word.
    AtWordStarts,
}

/// A query as its terms.
pub(crate) struct Query(Vec<Vec<char>>);

impl Query {
    pub fn new(query: &str) -> Self {
        let terms = query.split_whitespace().map(|term| Text::new(term).letters);
        Query(terms.filter(|term| !term.is_empty()).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How well the texts of one row match, the most telling text first. `None`: they do not.
    pub fn score(&self, texts: &[&str]) -> Option<i64> {
        self.rank(texts).map(|(_, score)| score)
    }

    /// As `score`, and where the row matches: the first of the texts is its title.
    pub fn rank(&self, texts: &[&str]) -> Option<(Kind, i64)> {
        let texts: Vec<Text> = texts.iter().map(|text| Text::new(text)).collect();
        let mut kind = Kind::AtWordStarts;
        let mut total = 0;
        for term in &self.0 {
            let found = texts.iter().zip(0..).filter_map(|(text, nth)| {
                let score = text.substring(term).max(text.chain(term))?;
                Some(score - nth * LATER_TEXT)
            });
            total += found.max()?;
            let in_title = texts.first().map(|title| title.kind(term));
            kind = kind.min(in_title.unwrap_or(Kind::Elsewhere));
        }
        Some((kind, total))
    }
}

/// Where a term is in a name. The smaller is the better match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum At {
    Start,
    LaterWord,
    MidWord,
}

/// A text without accents and capitals, and where its words are.
pub(crate) struct Text {
    letters: Vec<char>,
    words: Vec<(usize, usize)>,
}

/// An accent on its own, which does not count.
fn accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn apart(text: &str) -> String {
    let normalizer = DecomposingNormalizerBorrowed::new_nfd();
    normalizer.normalize(text).into_owned()
}

/// For each letter of `Text::new(text)`, from where to where its character is in `text`, in UTF-16
/// units.
pub(crate) fn places(text: &str) -> Vec<(u32, u32)> {
    let mut places: Vec<(u32, u32)> = Vec::new();
    let mut at = 0;
    for c in text.chars() {
        let next = at + c.len_utf16() as u32;
        let mut single = [0; 4];
        let letters = apart(c.encode_utf8(&mut single));
        let count = letters.chars().filter(|&c| !accent(c)).count();
        places.extend(std::iter::repeat_n((at, next), count));
        if count == 0
            && let Some(last) = places.last_mut()
        {
            last.1 = next;
        }
        at = next;
    }
    places
}

impl Text {
    pub fn letters(&self) -> &[char] {
        &self.letters
    }

    /// The best place of the term, and at which letter it starts there.
    pub fn find(&self, term: &[char]) -> Option<(At, usize)> {
        let found = self.letters.windows(term.len().max(1)).enumerate();
        let places = found.filter(|(_, here)| *here == term).map(|(at, _)| {
            let starts_a_word = self.words.iter().any(|&(start, _)| start == at);
            let place = match at {
                0 => At::Start,
                _ if starts_a_word => At::LaterWord,
                _ => At::MidWord,
            };
            (place, at)
        });
        places.min()
    }

    /// Whether one of the words starts with the term.
    pub fn starts_a_word_with(&self, term: &[char]) -> bool {
        let mut starts = self.words.iter().map(|&(start, _)| &self.letters[start..]);
        starts.any(|rest| rest.starts_with(term))
    }

    pub fn new(text: &str) -> Self {
        let letters: Vec<char> = apart(text).chars().filter(|&c| !accent(c)).collect();
        let mut words = Vec::new();
        let mut start = None;
        for (at, &c) in letters.iter().enumerate() {
            let after = letters.get(at + 1).copied();
            let ends =
                !c.is_alphanumeric() || start.is_some() && starts_a_word(letters[at - 1], c, after);
            if ends && let Some(start) = start.take() {
                words.push((start, at));
            }
            if c.is_alphanumeric() && start.is_none() {
                start = Some(at);
            }
        }
        words.extend(start.map(|start| (start, letters.len())));
        let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
        Text {
            letters: letters.into_iter().map(lower).collect(),
            words,
        }
    }

    /// How the term matches this text as a title.
    fn kind(&self, term: &[char]) -> Kind {
        if self.starts_a_word_with(term) || self.chain(term).is_some() {
            Kind::AtWordStarts
        } else if self.substring(term).is_some() {
            Kind::InTitle
        } else {
            Kind::Elsewhere
        }
    }

    /// The best score of the term as a plain substring.
    fn substring(&self, term: &[char]) -> Option<i64> {
        let found = self.letters.windows(term.len()).enumerate();
        let scores = found.filter(|(_, here)| *here == term).map(|(at, _)| {
            let word = self.words.partition_point(|&(_, end)| end <= at);
            if self.words.get(word).is_some_and(|&(start, _)| start == at) {
                let whole = self.words.iter().any(|&(_, end)| end == at + term.len());
                piece(term.len(), whole) - late(word)
            } else {
                (term.len() * term.len()) as i64 - MID_WORD - late(word)
            }
        });
        scores.max()
    }

    /// The best score of the term as starts of words, in order.
    fn chain(&self, term: &[char]) -> Option<i64> {
        let words = &self.words[..self.words.len().min(CHAIN_WORDS)];
        // best[done][word]: the score of the first `done` letters, the last piece in `word`.
        let mut best = vec![vec![None; words.len()]; term.len() + 1];
        for done in 0..term.len() {
            for (word, &(start, end)) in words.iter().enumerate() {
                let both = self.letters[start..end].iter().zip(&term[done..]);
                let shared = both.take_while(|(a, b)| a == b).count();
                for length in 1..=shared {
                    let from = if done == 0 {
                        Some(-late(word))
                    } else {
                        let before = (0..word).filter_map(|before| {
                            let skipped = word - before - 1;
                            // Single letters scattered over a text are noise.
                            if skipped > 0 && length < 2 {
                                return None;
                            }
                            let apart = skipped.min(FAR) as i64 * SKIPPED_WORD;
                            Some(best[done][before]? - EXTRA_PIECE - apart)
                        });
                        before.max()
                    };
                    if let Some(from) = from {
                        let score = from + piece(length, start + length == end);
                        let slot: &mut Option<i64> = &mut best[done + length][word];
                        *slot = (*slot).max(Some(score));
                    }
                }
            }
        }
        best[term.len()].iter().flatten().copied().max()
    }
}

/// Whether `c` starts a word after `before`, both letters or digits: camelCase, the end of an
/// acronym, or a border between letters and digits.
fn starts_a_word(before: char, c: char, after: Option<char>) -> bool {
    let camel = before.is_lowercase() && c.is_uppercase();
    let acronym_ends =
        before.is_uppercase() && c.is_uppercase() && after.is_some_and(char::is_lowercase);
    before.is_alphanumeric() && (camel || acronym_ends || before.is_numeric() != c.is_numeric())
}

fn piece(length: usize, whole: bool) -> i64 {
    let whole = if whole { WHOLE_WORD } else { 0 };
    (length * length) as i64 * LETTER + whole
}

fn late(word: usize) -> i64 {
    word.min(FAR) as i64 * LATER_WORD
}
