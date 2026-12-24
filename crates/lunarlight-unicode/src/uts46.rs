//! What UTS #46's mapping does to each character, read once from
//! `data/uts46.txt`.
//!
//! UTS #46 reads a name a person typed: before a label is checked, every
//! character of the name is kept, taken out or written as others (section
//! 5). The file holds which, for every character but those no label may
//! hold, which it leaves unwritten.

use std::sync::OnceLock;

use crate::set::{Set, point, run};

/// The mapping as it is written: a line for each status, its name and then
/// its runs, or each run with what it is mapped to.
const WRITTEN: &str = include_str!("../data/uts46.txt");

/// What UTS #46's mapping does to a character (section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status<'t> {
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
#[derive(Debug)]
pub struct Mapping {
    valid: Set,
    ignored: Set,
    deviation: Runs,
    mapped: Runs,
    /// Every text a run is mapped to, one after another.
    pool: Vec<char>,
}

impl Mapping {
    /// The mapping, read the first time it is asked for.
    ///
    /// ```
    /// use lunarlight_unicode::uts46::{Mapping, Status};
    ///
    /// let mapping = Mapping::get();
    /// assert_eq!(mapping.status('\u{df}'), Status::Deviation(&['s', 's']));
    /// assert_eq!(mapping.status('\u{ad}'), Status::Ignored);
    /// ```
    #[must_use]
    pub fn get() -> &'static Self {
        static MAPPED: OnceLock<Mapping> = OnceLock::new();
        MAPPED.get_or_init(|| Self::read(WRITTEN))
    }

    fn read(written: &str) -> Self {
        let mut mapping = Self {
            valid: Set::default(),
            ignored: Set::default(),
            deviation: Runs::new(),
            mapped: Runs::new(),
            pool: Vec::new(),
        };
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
    #[must_use]
    pub fn status(&self, character: char) -> Status<'_> {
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
