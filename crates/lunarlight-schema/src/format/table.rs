//! What IDNA2008 asks of each character a U-label may hold, read once from
//! `data/idna.txt`, which `data/regenerate.py` writes and the TypeScript
//! package reads too.

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The tables as they are written: a line for each, its name and then its
/// runs of code points, in hexadecimal.
const WRITTEN: &str = include_str!("../../data/idna.txt");

/// A set of code points, as runs in order that do not overlap.
#[derive(Debug, Default)]
pub(crate) struct Set(Vec<(u32, u32)>);

impl Set {
    /// The runs of `words`, each `first-last` or one code point alone. The
    /// file is this crate's own, and a word that is no run is left out,
    /// which the tests of the tables would show.
    fn read<'w>(words: impl Iterator<Item = &'w str>) -> Self {
        Self(
            words
                .filter_map(|word| {
                    let (first, last) = word.split_once('-').unwrap_or((word, word));
                    Some((point(first)?, point(last)?))
                })
                .collect(),
        )
    }

    /// Whether it holds `character`.
    pub(crate) fn contains(&self, character: char) -> bool {
        let point = u32::from(character);
        let after = self.0.partition_point(|(_, last)| *last < point);
        self.0.get(after).is_some_and(|(first, _)| *first <= point)
    }
}

/// A code point written in hexadecimal.
fn point(word: &str) -> Option<u32> {
    u32::from_str_radix(word, 16).ok()
}

/// The classes of RFC 5893's Bidi rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bidi {
    L,
    R,
    Al,
    An,
    En,
    Es,
    Cs,
    Et,
    On,
    Bn,
    Nsm,
}

/// Every class but `L`, by its name in the file: `L` is every other
/// character's.
const BIDI: [(&str, Bidi); 10] = [
    ("R", Bidi::R),
    ("AL", Bidi::Al),
    ("AN", Bidi::An),
    ("EN", Bidi::En),
    ("ES", Bidi::Es),
    ("CS", Bidi::Cs),
    ("ET", Bidi::Et),
    ("ON", Bidi::On),
    ("BN", Bidi::Bn),
    ("NSM", Bidi::Nsm),
];

/// The joining types the rule of ZERO WIDTH NON-JOINER reads; every other
/// character's is none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Joining {
    Dual,
    Left,
    Right,
    Transparent,
    None,
}

const JOINING: [(&str, Joining); 4] = [
    ("D", Joining::Dual),
    ("L", Joining::Left),
    ("R", Joining::Right),
    ("T", Joining::Transparent),
];

/// What the file says.
#[derive(Debug, Default)]
pub(crate) struct Tables {
    /// The characters RFC 5892 derives as PVALID.
    pub(crate) pvalid: Set,
    /// The combining marks a U-label may hold, which none begins with.
    pub(crate) marks: Set,
    bidi: Vec<(Bidi, Set)>,
    joining: Vec<(Joining, Set)>,
    scripts: Vec<(String, Set)>,
    classes: Vec<(u8, Set)>,
    /// Each canonical composition, by its two characters.
    pub(crate) composed: BTreeMap<(char, char), char>,
    /// The two characters each composite is written as.
    pub(crate) decomposed: BTreeMap<char, (char, char)>,
}

impl Tables {
    /// The tables, read the first time they are asked for.
    pub(crate) fn get() -> &'static Self {
        static TABLES: OnceLock<Tables> = OnceLock::new();
        TABLES.get_or_init(|| Self::read(WRITTEN))
    }

    fn read(written: &str) -> Self {
        let mut tables = Self::default();
        for line in written.lines() {
            let mut words = line.split(' ');
            match words.next() {
                Some("pvalid") => tables.pvalid = Set::read(words),
                Some("mark") => tables.marks = Set::read(words),
                Some("bidi") => {
                    let name = words.next().unwrap_or_default();
                    if let Some((_, class)) = BIDI.iter().find(|(written, _)| *written == name) {
                        tables.bidi.push((*class, Set::read(words)));
                    }
                }
                Some("joining") => {
                    let name = words.next().unwrap_or_default();
                    if let Some((_, kind)) = JOINING.iter().find(|(written, _)| *written == name) {
                        tables.joining.push((*kind, Set::read(words)));
                    }
                }
                Some("script") => {
                    let name = words.next().unwrap_or_default().to_owned();
                    tables.scripts.push((name, Set::read(words)));
                }
                Some("ccc") => {
                    if let Some(class) = words.next().and_then(|class| class.parse().ok()) {
                        tables.classes.push((class, Set::read(words)));
                    }
                }
                Some("compose") => {
                    for (first, second, composite) in words.filter_map(composition) {
                        tables.composed.insert((first, second), composite);
                        tables.decomposed.insert(composite, (first, second));
                    }
                }
                _ => {}
            }
        }
        tables
    }

    /// The Bidi class of `character`.
    pub(crate) fn bidi(&self, character: char) -> Bidi {
        self.bidi
            .iter()
            .find(|(_, set)| set.contains(character))
            .map_or(Bidi::L, |(class, _)| *class)
    }

    /// The joining type of `character`.
    pub(crate) fn joining(&self, character: char) -> Joining {
        self.joining
            .iter()
            .find(|(_, set)| set.contains(character))
            .map_or(Joining::None, |(kind, _)| *kind)
    }

    /// Whether `character` is of the script `name`.
    pub(crate) fn script(&self, character: char, name: &str) -> bool {
        self.scripts
            .iter()
            .any(|(script, set)| script == name && set.contains(character))
    }

    /// The canonical combining class of `character`.
    pub(crate) fn class(&self, character: char) -> u8 {
        self.classes
            .iter()
            .find(|(_, set)| set.contains(character))
            .map_or(0, |(class, _)| *class)
    }
}

/// A composition written `first+second=composite`.
fn composition(word: &str) -> Option<(char, char, char)> {
    let (parts, composite) = word.split_once('=')?;
    let (first, second) = parts.split_once('+')?;
    let character = |word: &str| point(word).and_then(char::from_u32);
    Some((character(first)?, character(second)?, character(composite)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_the_file_is_read() {
        let tables = Tables::get();
        assert!(tables.pvalid.contains('a') && tables.pvalid.contains('\u{e9}'));
        assert!(!tables.pvalid.contains('A') && !tables.pvalid.contains('\u{b7}'));
        assert!(tables.marks.contains('\u{301}') && !tables.marks.contains('a'));
        assert_eq!(tables.bidi.len(), BIDI.len());
        assert_eq!(tables.joining.len(), JOINING.len());
        assert_eq!(tables.scripts.len(), 5);
        assert_eq!(tables.bidi('a'), Bidi::L);
        assert_eq!(tables.bidi('\u{5d0}'), Bidi::R);
        assert_eq!(tables.bidi('\u{628}'), Bidi::Al);
        assert_eq!(tables.bidi('\u{660}'), Bidi::An);
        assert_eq!(tables.bidi('1'), Bidi::En);
        assert_eq!(tables.bidi('-'), Bidi::Es);
        assert_eq!(tables.bidi('\u{200c}'), Bidi::Bn);
        assert_eq!(tables.bidi('\u{300}'), Bidi::Nsm);
        assert_eq!(tables.bidi('\u{b7}'), Bidi::On);
        assert_eq!(tables.joining('\u{628}'), Joining::Dual);
        assert_eq!(tables.joining('\u{627}'), Joining::Right);
        assert_eq!(tables.joining('\u{a872}'), Joining::Left);
        assert_eq!(tables.joining('\u{64b}'), Joining::Transparent);
        assert_eq!(tables.joining('a'), Joining::None);
        // THIN YEH, which Unicode 14 added, and PEPET, a mark Unicode 16 added
        // and ArabicShaping.txt leaves to its general category.
        assert_eq!(tables.joining('\u{886}'), Joining::Dual);
        assert_eq!(tables.joining('\u{897}'), Joining::Transparent);
        assert!(tables.script('\u{3b1}', "Greek") && !tables.script('a', "Greek"));
        assert!(tables.script('\u{4e08}', "Han") && !tables.script('\u{4e08}', "Hebrew"));
        assert_eq!(tables.class('\u{94d}'), 9);
        assert_eq!(tables.class('\u{301}'), 230);
        assert_eq!(tables.class('a'), 0);
        assert_eq!(tables.composed.get(&('a', '\u{301}')), Some(&'\u{e1}'));
        assert_eq!(tables.decomposed.get(&'\u{e1}'), Some(&('a', '\u{301}')));
    }

    #[test]
    fn a_word_that_is_no_run_is_left_out() {
        let set = Set::read(["x", "10-y", "20", "30-31"].into_iter());
        assert_eq!(set.0, [(0x20, 0x20), (0x30, 0x31)]);
        assert!(set.contains('\u{31}') && !set.contains('\u{32}') && !set.contains('\u{1f}'));
        let tables = Tables::read(
            "bidi XX 1\njoining Q 1\nccc x 1\ncompose 61+300 x=1=2 61+301=e1\nother 1",
        );
        assert!(tables.bidi.is_empty() && tables.joining.is_empty() && tables.classes.is_empty());
        assert_eq!(tables.composed.len(), 1);
    }
}
