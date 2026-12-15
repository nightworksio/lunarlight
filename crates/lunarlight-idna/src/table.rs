//! What IDNA asks of each character a label may hold, read once from
//! `data/idna.txt`, and what UTS #46's mapping does to each character, read
//! once from `data/uts46.txt`. `data/regenerate.py` writes both, and the
//! TypeScript package of `schema` reads the first too.

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The tables as they are written: a line for each, its name and then its
/// runs of code points, in hexadecimal.
const WRITTEN: &str = include_str!("../data/idna.txt");

/// The mapping as it is written: a line for each status, its name and then
/// its runs, or each run with what it is mapped to.
const MAPPING: &str = include_str!("../data/uts46.txt");

/// A set of code points, as runs in order that do not overlap.
#[derive(Debug, Default)]
pub(crate) struct Set(Vec<(u32, u32)>);

impl Set {
    /// The runs of `words`, each `first-last` or one code point alone. The
    /// file is this crate's own, and a word that is no run is left out,
    /// which the tests of the tables would show.
    fn read<'w>(words: impl Iterator<Item = &'w str>) -> Self {
        Self(words.filter_map(run).collect())
    }

    /// Whether it holds `character`.
    pub(crate) fn contains(&self, character: char) -> bool {
        let point = u32::from(character);
        let after = self.0.partition_point(|(_, last)| *last < point);
        self.0.get(after).is_some_and(|(first, _)| *first <= point)
    }
}

/// A run written `first-last`, or one code point alone.
fn run(word: &str) -> Option<(u32, u32)> {
    let (first, last) = word.split_once('-').unwrap_or((word, word));
    Some((point(first)?, point(last)?))
}

/// A code point written in hexadecimal.
fn point(word: &str) -> Option<u32> {
    u32::from_str_radix(word, 16).ok()
}

/// The classes of RFC 5893's Bidi rule, and `Other` for every class the
/// rule names none of, which it takes in no label.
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
    /// The combining marks a label may hold, which none begins with.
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

/// What UTS #46's mapping does to a character (section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status<'t> {
    /// It is kept, and a label may hold it.
    Valid,
    /// It is taken out.
    Ignored,
    /// It is written as these characters instead.
    Mapped(&'t [char]),
    /// It is kept where the processing is nontransitional, and written as
    /// these characters where it is transitional.
    Deviation(&'t [char]),
    /// It is kept, and no label may hold it.
    Disallowed,
}

/// Each run of characters mapped alike: its first and last code points,
/// and where in the pool what they are mapped to is.
type Runs = Vec<(u32, u32, usize, usize)>;

/// What the mapping file says.
#[derive(Debug, Default)]
pub(crate) struct Mapping {
    valid: Set,
    ignored: Set,
    deviation: Runs,
    mapped: Runs,
    /// Every text a run is mapped to, one after another.
    pool: Vec<char>,
}

impl Mapping {
    /// The mapping, read the first time it is asked for.
    pub(crate) fn get() -> &'static Self {
        static MAPPED: OnceLock<Mapping> = OnceLock::new();
        MAPPED.get_or_init(|| Self::read(MAPPING))
    }

    fn read(written: &str) -> Self {
        let mut mapping = Self::default();
        for line in written.lines() {
            let mut words = line.split(' ');
            match words.next() {
                Some("valid") => mapping.valid = Set::read(words),
                Some("ignored") => mapping.ignored = Set::read(words),
                Some("deviation") => mapping.deviation = mapping.runs(words),
                Some("mapped") => mapping.mapped = mapping.runs(words),
                _ => {}
            }
        }
        mapping
    }

    /// The runs `words` write, each `first[-last]=target`, the target's
    /// characters parted by `+` and none where it is empty, each target
    /// put in the pool.
    fn runs<'w>(&mut self, words: impl Iterator<Item = &'w str>) -> Runs {
        let mut runs = Vec::new();
        for word in words {
            let Some((written, target)) = word.split_once('=') else {
                continue;
            };
            let Some((first, last)) = run(written) else {
                continue;
            };
            let start = self.pool.len();
            self.pool.extend(
                target
                    .split('+')
                    .filter_map(|part| point(part).and_then(char::from_u32)),
            );
            runs.push((first, last, start, self.pool.len()));
        }
        runs
    }

    /// What the mapping does to `character`.
    pub(crate) fn status(&self, character: char) -> Status<'_> {
        if self.valid.contains(character) {
            return Status::Valid;
        }
        if let Some(target) = self.target(&self.mapped, character) {
            return Status::Mapped(target);
        }
        if self.ignored.contains(character) {
            return Status::Ignored;
        }
        match self.target(&self.deviation, character) {
            Some(target) => Status::Deviation(target),
            None => Status::Disallowed,
        }
    }

    /// What the run of `runs` that holds `character` maps it to.
    fn target(&self, runs: &Runs, character: char) -> Option<&[char]> {
        let point = u32::from(character);
        let after = runs.partition_point(|(_, last, _, _)| *last < point);
        let (first, _, start, end) = runs.get(after)?;
        if *first > point {
            return None;
        }
        self.pool.get(*start..*end)
    }
}

#[cfg(test)]
mod tests;
