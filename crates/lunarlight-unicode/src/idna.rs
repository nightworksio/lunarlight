//! What IDNA asks of each character a label may hold, read once from
//! `data/idna.txt`.
//!
//! RFC 5891, 5892 and 5893 each read a property of Unicode's of a
//! character: whether RFC 5892 derives it as PVALID, its Bidi class, its
//! joining type, its script and its canonical combining class. NFC, which
//! a label is written in, reads the last and the canonical compositions.
//! The file holds each for every character a label may hold under
//! IDNA2008 or once UTS #46 has mapped it, and for no other: of a
//! character no label holds, [`Tables`] answers as of one that has none
//! of them.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::set::{Set, point};

/// The tables as they are written: a line for each, its name and then its
/// runs of code points, in hexadecimal.
const WRITTEN: &str = include_str!("../data/idna.txt");

/// The classes of RFC 5893's Bidi rule, and `Other` for every class the
/// rule names none of, which it takes in no label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bidi {
    /// Left to right: a letter of a script written so, and every character
    /// the file lists under no class.
    L,
    /// Right to left: a letter of Hebrew and of the scripts written as it
    /// is.
    R,
    /// A letter of Arabic and of the scripts written as it is.
    Al,
    /// An Arabic number.
    An,
    /// A European number.
    En,
    /// What separates the digits of a European number, as a plus sign or a
    /// hyphen does.
    Es,
    /// What separates numbers of either kind, as a comma or a colon does.
    Cs,
    /// What ends a European number, as a currency sign does.
    Et,
    /// Another neutral, as a symbol is.
    On,
    /// A boundary neutral, as a control or a joiner is.
    Bn,
    /// A mark that takes no space of its own.
    Nsm,
    /// Any class the rule names none of: a paragraph's or a segment's
    /// separator, white space and the explicit embeddings, overrides and
    /// isolates.
    Other,
}

/// Every class but `L`, by its name in the file: `L` is every other
/// character's.
const BIDI: [(&str, Bidi); 22] = [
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
    ("B", Bidi::Other),
    ("S", Bidi::Other),
    ("WS", Bidi::Other),
    ("LRE", Bidi::Other),
    ("LRO", Bidi::Other),
    ("RLE", Bidi::Other),
    ("RLO", Bidi::Other),
    ("PDF", Bidi::Other),
    ("LRI", Bidi::Other),
    ("RLI", Bidi::Other),
    ("FSI", Bidi::Other),
    ("PDI", Bidi::Other),
];

/// The joining types the rule of ZERO WIDTH NON-JOINER reads; every other
/// character's is none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joining {
    /// It joins the character on each side of it.
    Dual,
    /// It joins the character after it alone.
    Left,
    /// It joins the character before it alone.
    Right,
    /// It joins nothing and parts nothing: the characters on each side of
    /// it join as if it were not there.
    Transparent,
    /// It joins nothing.
    None,
}

const JOINING: [(&str, Joining); 4] = [
    ("D", Joining::Dual),
    ("L", Joining::Left),
    ("R", Joining::Right),
    ("T", Joining::Transparent),
];

/// What the file says.
#[derive(Debug)]
pub struct Tables {
    pvalid: Set,
    marks: Set,
    bidi: Vec<(Bidi, Set)>,
    joining: Vec<(Joining, Set)>,
    scripts: Vec<(String, Set)>,
    classes: Vec<(u8, Set)>,
    composed: BTreeMap<(char, char), char>,
    decomposed: BTreeMap<char, (char, char)>,
}

impl Tables {
    /// The tables, read the first time they are asked for.
    ///
    /// ```
    /// use lunarlight_unicode::idna::{Bidi, Tables};
    ///
    /// let tables = Tables::get();
    /// assert!(tables.is_pvalid('\u{e9}') && !tables.is_pvalid('A'));
    /// assert_eq!(tables.bidi('\u{5d0}'), Bidi::R);
    /// ```
    #[must_use]
    pub fn get() -> &'static Self {
        static TABLES: OnceLock<Tables> = OnceLock::new();
        TABLES.get_or_init(|| Self::read(WRITTEN))
    }

    fn read(written: &str) -> Self {
        let mut tables = Self {
            pvalid: Set::default(),
            marks: Set::default(),
            bidi: Vec::new(),
            joining: Vec::new(),
            scripts: Vec::new(),
            classes: Vec::new(),
            composed: BTreeMap::new(),
            decomposed: BTreeMap::new(),
        };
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

    /// Whether RFC 5892 (section 3) derives `character` as PVALID. A
    /// CONTEXTJ or CONTEXTO character is not: each is taken by its rule,
    /// which the reader of a label holds.
    #[must_use]
    pub fn is_pvalid(&self, character: char) -> bool {
        self.pvalid.contains(character)
    }

    /// Whether `character` is a combining mark a label may hold, which no
    /// label begins with. A mark no label may hold is not one here, so a
    /// label that begins with it is refused for the character and not for
    /// its place; [`is_mark`](crate::is_mark) says whether a character is
    /// a mark at all.
    #[must_use]
    pub fn is_mark(&self, character: char) -> bool {
        self.marks.contains(character)
    }

    /// The Bidi class of `character`.
    #[must_use]
    pub fn bidi(&self, character: char) -> Bidi {
        self.bidi
            .iter()
            .find(|(_, set)| set.contains(character))
            .map_or(Bidi::L, |(class, _)| *class)
    }

    /// The joining type of `character`.
    #[must_use]
    pub fn joining(&self, character: char) -> Joining {
        self.joining
            .iter()
            .find(|(_, set)| set.contains(character))
            .map_or(Joining::None, |(kind, _)| *kind)
    }

    /// Whether `character` is of the script `name`, as Unicode writes it:
    /// `Greek`, `Hebrew`, `Hiragana`, `Katakana` or `Han`, the scripts the
    /// rules of RFC 5892's appendix A read. It is of no other.
    #[must_use]
    pub fn script(&self, character: char, name: &str) -> bool {
        self.scripts
            .iter()
            .any(|(script, set)| script == name && set.contains(character))
    }

    /// The canonical combining class of `character`.
    #[must_use]
    pub fn class(&self, character: char) -> u8 {
        self.classes
            .iter()
            .find(|(_, set)| set.contains(character))
            .map_or(0, |(class, _)| *class)
    }

    /// The character NFC writes `first` and `second` as, where the two
    /// compose. A Hangul syllable is composed by arithmetic, as Unicode
    /// writes it (section 3.12), and is not answered here.
    #[must_use]
    pub fn composed(&self, first: char, second: char) -> Option<char> {
        self.composed.get(&(first, second)).copied()
    }

    /// The two characters `composite` is taken apart into, where it is a
    /// composition [`composed`](Self::composed) makes.
    #[must_use]
    pub fn decomposed(&self, composite: char) -> Option<(char, char)> {
        self.decomposed.get(&composite).copied()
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
mod tests;
