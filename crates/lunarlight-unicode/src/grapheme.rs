//! Where a grapheme cluster ends in a text: what a reader takes for one
//! character, as UAX #29 says, at the version every table is of.
//!
//! A limit set in characters as a person counts them is a limit in
//! extended grapheme clusters: `é` written as a letter and an accent, a
//! flag, a family of emoji joined into one, a syllable of Hangul written
//! as its jamo and a conjunct of Devanagari are each one. An engine counts
//! them by the Unicode it was built with, so two count one text apart.
//! These count by `data/graphemes.txt`, which holds what the rules read of
//! each character.
//!
//! A text is read once from its start, a character at a time, and what
//! the rules ask of the characters before one is kept as the cluster is
//! read, in a few words of state whatever the text's length: the
//! character before, whether the flags so far are an odd number, how far
//! a sequence of emoji has come and how far a conjunct has. Nothing is
//! read twice and nothing is allocated, and every text has an answer.
//!
//! The rules are GB1 to GB999 of Unicode 17.0.0's UAX #29, for extended
//! clusters, `GB9c` among them. `data/grapheme-break-test.txt` holds every
//! test Unicode publishes of them, and the tests here run each.

use std::sync::OnceLock;

use crate::set::Kinds;

const WRITTEN: &str = include_str!("../data/graphemes.txt");

/// The first syllable of Hangul, and how many of them begin with one
/// leading consonant and one vowel: the first of each such run has no
/// trailing consonant (the Unicode Standard, section 3.12).
const SYLLABLES: u32 = 0xAC00;
const TRAILING: u32 = 28;

/// What the rules read of a character: its `Grapheme_Cluster_Break`, told
/// further apart by its `Indic_Conjunct_Break` and by whether it is
/// `Extended_Pictographic`, which no character has two of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Break {
    /// A character no line of the file holds.
    Other,
    /// U+000D.
    Cr,
    /// U+000A.
    Lf,
    /// Another control, a format character or a separator of lines.
    Control,
    /// A mark, or another character that extends the one before it, which
    /// a conjunct may hold.
    Extend,
    /// A virama that links two consonants into a conjunct.
    Linker,
    /// A character that extends the one before it and ends a conjunct:
    /// U+200C.
    ExtendAlone,
    /// U+200D, which joins emoji and which a conjunct may hold.
    Zwj,
    /// A regional indicator, two of which are a flag.
    Flag,
    /// A character that stands before the one it belongs to.
    Prepend,
    /// A mark that takes space of its own.
    SpacingMark,
    /// A leading consonant of Hangul.
    L,
    /// A vowel of Hangul.
    V,
    /// A trailing consonant of Hangul.
    T,
    /// A syllable of Hangul without a trailing consonant.
    Lv,
    /// A syllable of Hangul with one.
    Lvt,
    /// A consonant a conjunct is made of.
    Consonant,
    /// An emoji, or a character kept for one.
    Pictograph,
}

/// Each line of the file, by its name. A syllable of Hangul is on one
/// line, and which of the two it is is counted.
const LINES: [(&str, Break); 16] = [
    ("CR", Break::Cr),
    ("LF", Break::Lf),
    ("Control", Break::Control),
    ("Extend", Break::Extend),
    ("Linker", Break::Linker),
    ("Extend_Alone", Break::ExtendAlone),
    ("ZWJ", Break::Zwj),
    ("Regional_Indicator", Break::Flag),
    ("Prepend", Break::Prepend),
    ("SpacingMark", Break::SpacingMark),
    ("L", Break::L),
    ("V", Break::V),
    ("T", Break::T),
    ("Syllable", Break::Lvt),
    ("Consonant", Break::Consonant),
    ("Extended_Pictographic", Break::Pictograph),
];

impl Break {
    /// What `character` is, by the file, read the first time one is asked.
    fn of(character: char) -> Self {
        static READ: OnceLock<Kinds<Break>> = OnceLock::new();
        let read = READ.get_or_init(|| Kinds::lines(WRITTEN, &LINES));
        match read.of(character) {
            Some(Self::Lvt)
                if u32::from(character)
                    .wrapping_sub(SYLLABLES)
                    .is_multiple_of(TRAILING) =>
            {
                Self::Lv
            }
            found => found.unwrap_or(Self::Other),
        }
    }

    /// Whether a cluster ends on both sides of it, but between a CR and
    /// its LF (GB4, GB5).
    fn stands_alone(self) -> bool {
        matches!(self, Self::Cr | Self::Lf | Self::Control)
    }
}

/// How far a sequence of emoji joined by U+200D has come (GB11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emoji {
    /// The cluster ends in no such sequence.
    No,
    /// An emoji, and any characters that extend it.
    Begun,
    /// Those, and U+200D last: an emoji after it is of the cluster.
    Joined,
}

/// How far a conjunct has come (`GB9c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Conjunct {
    /// The cluster ends in no consonant a conjunct could go on from.
    No,
    /// A consonant, and any characters that extend it, none a linker.
    Begun,
    /// Those with a linker among them: a consonant after it is of the
    /// cluster.
    Linked,
}

/// What the rules ask of a cluster as far as it has been read.
#[derive(Debug)]
struct Cluster {
    last: Break,
    /// Whether the cluster ends in an odd number of regional indicators,
    /// so that the next one makes a flag with the last (GB12, GB13).
    odd: bool,
    emoji: Emoji,
    conjunct: Conjunct,
}

impl Cluster {
    /// A cluster of its first character.
    fn begun(first: Break) -> Self {
        let mut cluster = Self {
            last: first,
            odd: false,
            emoji: Emoji::No,
            conjunct: Conjunct::No,
        };
        cluster.take(first);
        cluster
    }

    /// Whether `next` is of the cluster, which then holds it.
    fn takes(&mut self, next: Break) -> bool {
        let joined = self.joins(next);
        if joined {
            self.take(next);
        }
        joined
    }

    /// Whether no cluster ends between the cluster's last character and
    /// `next`.
    fn joins(&self, next: Break) -> bool {
        // GB3.
        if self.last == Break::Cr && next == Break::Lf {
            return true;
        }
        // GB4 and GB5.
        if self.last.stands_alone() || next.stands_alone() {
            return false;
        }
        let joined = match next {
            // GB9 and GB9a.
            Break::Extend
            | Break::Linker
            | Break::ExtendAlone
            | Break::Zwj
            | Break::SpacingMark => true,
            // GB6.
            Break::L | Break::Lv | Break::Lvt => self.last == Break::L,
            // GB6 and GB7.
            Break::V => matches!(self.last, Break::L | Break::Lv | Break::V),
            // GB7 and GB8.
            Break::T => matches!(self.last, Break::Lv | Break::V | Break::Lvt | Break::T),
            // GB9c.
            Break::Consonant => self.conjunct == Conjunct::Linked,
            // GB11.
            Break::Pictograph => self.emoji == Emoji::Joined,
            // GB12 and GB13.
            Break::Flag => self.odd,
            Break::Other | Break::Prepend | Break::Cr | Break::Lf | Break::Control => false,
        };
        // GB9b, and GB999 where nothing joined them.
        joined || self.last == Break::Prepend
    }

    /// Holds `next` as the cluster's last character.
    fn take(&mut self, next: Break) {
        self.odd = next == Break::Flag && !self.odd;
        self.emoji = match (next, self.emoji) {
            (Break::Pictograph, _)
            | (Break::Extend | Break::Linker | Break::ExtendAlone, Emoji::Begun) => Emoji::Begun,
            (Break::Zwj, Emoji::Begun) => Emoji::Joined,
            _ => Emoji::No,
        };
        self.conjunct = match (next, self.conjunct) {
            (Break::Consonant, _) => Conjunct::Begun,
            (Break::Linker, Conjunct::Begun | Conjunct::Linked) => Conjunct::Linked,
            (Break::Extend | Break::Zwj, kept) => kept,
            _ => Conjunct::No,
        };
        self.last = next;
    }
}

/// Where each grapheme cluster of a text ends, as [`ends`] gives them.
#[derive(Debug, Clone)]
pub struct Ends<'t> {
    text: &'t str,
    /// Where the next cluster begins.
    at: usize,
}

impl Iterator for Ends<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let rest = self.text.get(self.at..)?;
        let mut characters = rest.char_indices();
        let (_, first) = characters.next()?;
        let mut cluster = Cluster::begun(Break::of(first));
        let length = characters
            .find(|(_, character)| !cluster.takes(Break::of(*character)))
            .map_or(rest.len(), |(at, _)| at);
        self.at = self.at.saturating_add(length);
        Some(self.at)
    }
}

/// The grapheme clusters of a text, as [`clusters`] gives them.
#[derive(Debug, Clone)]
pub struct Clusters<'t>(Ends<'t>);

impl<'t> Iterator for Clusters<'t> {
    type Item = &'t str;

    fn next(&mut self) -> Option<&'t str> {
        let from = self.0.at;
        let to = self.0.next()?;
        self.0.text.get(from..to)
    }
}

/// Where each extended grapheme cluster of `text` ends: the number of
/// bytes of the text, as UTF-8, up to and with the cluster. Each is more
/// than the one before and on a boundary of a character, and the last is
/// the text's length. An empty text has none.
///
/// ```
/// use lunarlight_unicode::grapheme;
///
/// // A letter and its accent, a line's end, and a flag.
/// let ends: Vec<usize> = grapheme::ends("e\u{301}\r\n🇳🇱").collect();
/// assert_eq!(ends, [3, 5, 13]);
/// ```
#[must_use]
pub fn ends(text: &str) -> Ends<'_> {
    Ends { text, at: 0 }
}

/// The extended grapheme clusters of `text`, in its order, which together
/// are the whole of it.
///
/// ```
/// use lunarlight_unicode::grapheme;
///
/// let clusters: Vec<&str> = grapheme::clusters("각👩\u{200d}💻!").collect();
/// assert_eq!(clusters, ["각", "👩\u{200d}💻", "!"]);
/// ```
#[must_use]
pub fn clusters(text: &str) -> Clusters<'_> {
    Clusters(ends(text))
}

/// How many extended grapheme clusters `text` holds.
///
/// ```
/// use lunarlight_unicode::grapheme;
///
/// assert_eq!(grapheme::count("क्षि 🇳🇱"), 3);
/// assert_eq!(grapheme::count(""), 0);
/// ```
#[must_use]
pub fn count(text: &str) -> usize {
    ends(text).count()
}

/// Where the first `clusters` extended grapheme clusters of `text` end, in
/// bytes, or `None` where the text holds fewer. No cluster ends at 0, so
/// that is the answer for none of them, of any text. The text is read as
/// far as the answer and no further.
///
/// A text held to a limit is cut there, and is longer than the limit
/// where the answer is before its end:
///
/// ```
/// use lunarlight_unicode::grapheme;
///
/// let text = "e\u{301}🇳🇱!";
/// assert_eq!(grapheme::end_of(text, 2), Some(11));
/// assert_eq!(grapheme::end_of(text, 3), Some(text.len()));
/// assert_eq!(grapheme::end_of(text, 4), None);
/// assert_eq!(grapheme::end_of(text, 0), Some(0));
/// ```
#[must_use]
pub fn end_of(text: &str, clusters: usize) -> Option<usize> {
    match clusters.checked_sub(1) {
        Some(before) => ends(text).nth(before),
        None => Some(0),
    }
}

#[cfg(test)]
mod tests;
