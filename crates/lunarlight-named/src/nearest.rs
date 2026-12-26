//! The known name a misspelt one most likely meant.
//!
//! A tool that refuses a name it does not know helps most by saying which
//! known name was meant: `newcode` is `newCode`, `tress` is `trees`. A name
//! is close enough when it is a few edits away, and a name close to
//! nothing has no suggestion, since a far guess misleads more than none.
//!
//! Every count here is of characters, Unicode scalar values, and never of
//! bytes: `ééé` is three characters and six bytes, and a budget counted in
//! bytes would let a name of accented letters drift twice as far as a name
//! of ASCII. It is what a Rust `char` is, what PHP reads from UTF-8 and what
//! JavaScript iterates a string by, so the twins count alike.

/// How many edits a misspelt name may be from a known one and still be
/// taken for it: one edit for every `letters_per_edit` characters of the
/// misspelt name, and never fewer than `fewest`, or, as [`Budget::adding`]
/// makes one, that share and `fewest` together.
///
/// A short name has few letters to go wrong, so a share of its length
/// alone would allow it none, and `fewest` lets a two-letter name still
/// find its one-letter slip. A long name has room for more slips, and a
/// share of its length lets it have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    fewest: usize,
    letters_per_edit: usize,
    adds: bool,
}

impl Budget {
    /// One edit, or one for every three characters of a longer name: a
    /// slip in a short name, and a few in a long one, but not a name that
    /// shares only some of its letters.
    pub const STANDARD: Self = Self::new(1, 3);

    /// A budget of `fewest` edits, or one for every `letters_per_edit`
    /// characters of the misspelt name where that is more. A
    /// `letters_per_edit` of 0 allows no share of the length, and
    /// `fewest` edits alone.
    #[must_use]
    pub const fn new(fewest: usize, letters_per_edit: usize) -> Self {
        Self {
            fewest,
            letters_per_edit,
            adds: false,
        }
    }

    /// A budget of `fewest` edits, and one more for every
    /// `letters_per_edit` characters of the misspelt name. It grows from
    /// the first characters on, where [`Budget::new`] allows `fewest`
    /// alone until the share of the length passes it. A `letters_per_edit`
    /// of 0 adds nothing.
    ///
    /// ```
    /// use lunarlight_named::Budget;
    ///
    /// assert_eq!(Budget::new(2, 4).allows("coverage"), 2);
    /// assert_eq!(Budget::adding(2, 4).allows("coverage"), 4);
    /// ```
    #[must_use]
    pub const fn adding(fewest: usize, letters_per_edit: usize) -> Self {
        Self {
            fewest,
            letters_per_edit,
            adds: true,
        }
    }

    /// The fewest edits it allows any name.
    #[must_use]
    pub const fn fewest(self) -> usize {
        self.fewest
    }

    /// How many characters of a name each further edit takes, or 0 where
    /// the length allows none.
    #[must_use]
    pub const fn letters_per_edit(self) -> usize {
        self.letters_per_edit
    }

    /// Whether the share of the length is added to the fewest, as
    /// [`Budget::adding`] makes one, or allowed in its place where it is
    /// more.
    #[must_use]
    pub const fn adds(self) -> bool {
        self.adds
    }

    /// How many edits it allows `name`, counted from its characters.
    #[must_use]
    pub fn allows(self, name: &str) -> usize {
        self.allowed(name.chars().count())
    }

    fn allowed(self, characters: usize) -> usize {
        let share = characters
            .checked_div(self.letters_per_edit)
            .unwrap_or_default();
        if self.adds {
            // A budget of the most there is allows every name already.
            self.fewest.saturating_add(share)
        } else {
            self.fewest.max(share)
        }
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// How many characters must be inserted, removed or replaced to make `one`
/// into `other`: their Levenshtein distance, in characters. Case counts:
/// `a` and `A` are one edit apart.
#[must_use]
pub fn edits(one: &str, other: &str) -> usize {
    let one: Vec<char> = one.chars().collect();
    let other: Vec<char> = other.chars().collect();
    // Neither is further than the longer is long, so the bound is never met.
    within(&one, &other, one.len().max(other.len())).unwrap_or(usize::MAX)
}

/// The name of `known` that `name` most likely meant: the one fewest edits
/// from it, within what `budget` allows `name`, or none where no name is
/// that near.
///
/// Letters are compared without their case, ASCII's alone: `newcode` is
/// `newCode` with no edit, since a name typed in another case is the
/// commonest slip there is. Only ASCII's letters are folded, as every
/// language folds them alike; Unicode's full folding differs with the
/// version of Unicode each language has, and would give each another
/// answer. Where two names are equally near, one that `name` is the start
/// of wins, compared without ASCII's case: whoever typed `Ki` meant `KiB`
/// and not `kB`, since the letters typed are the ones meant and the slip
/// is in what was left out. Of names still equal, the first in `known` is
/// the one: the caller orders `known` to say which it would rather
/// suggest. The name is answered as `known` writes it.
///
/// No name is compared further than the budget: one whose length alone
/// differs by more is passed over uncounted, and a count stops once every
/// way on is over it, so a long name costs no more than the known names
/// it is near.
#[must_use]
pub fn nearest<'k>(
    name: &str,
    known: impl IntoIterator<Item = &'k str>,
    budget: Budget,
) -> Option<&'k str> {
    let asked = folded(name);
    let mut most = budget.allowed(asked.len());
    // The name found, how many edits it is from `name`, and whether `name`
    // is the start of it.
    let mut found: Option<(&'k str, usize, bool)> = None;
    for candidate in known {
        let letters = folded(candidate);
        let Some(edits) = within(&asked, &letters, most) else {
            continue;
        };
        let begun = letters.starts_with(&asked);
        // Of names equally near, one `name` begins wins over one it does
        // not, as `KiB` over `kB` for `Ki`.
        if found.is_some_and(|(_, before, began)| edits == before && (began || !begun)) {
            continue;
        }
        found = Some((candidate, edits, begun));
        // After a name `name` begins, only a nearer one is taken, so the
        // first of equals stays; after any other, an equally near one that
        // `name` begins is taken too. None is nearer than none at all.
        match (begun, edits.checked_sub(1)) {
            (false, _) => most = edits,
            (true, Some(fewer)) => most = fewer,
            (true, None) => break,
        }
    }
    found.map(|(name, _, _)| name)
}

/// The characters of `name`, each ASCII capital as its small letter.
fn folded(name: &str) -> Vec<char> {
    name.chars()
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}

/// How many characters must be inserted, removed or replaced to make `one`
/// into `other`, where that is at most `most`, or none where it is more:
/// [`edits`] within a bound, over characters already split, so that a name
/// compared with many is split once. Case counts.
///
/// Only the cells of the table that are `most` or fewer from its diagonal
/// are counted, since no way through another stays within the bound, and a
/// count stops once every way on is over it. The work is in proportion to
/// the shorter's length times `most`, and two whose lengths alone differ by
/// more are answered at once.
#[must_use]
pub fn within(one: &[char], other: &[char], most: usize) -> Option<usize> {
    if one.len().abs_diff(other.len()) > most {
        return None;
    }
    // One row of the table, overwritten in place: before a cell is written
    // it holds the value above it. A cell further from the diagonal than
    // `most` is never counted, and one that is read holds more than `most`,
    // which is all that is asked of it: the first column's `here` is more
    // where the band is past it, and a cell right of the band holds its
    // column. A cell is at most the longer's length, so no sum of one
    // passes `usize::MAX`.
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (above, left) in one.iter().enumerate() {
        let here = above.saturating_add(1);
        let start = here.saturating_sub(most);
        let end = here.saturating_add(most).min(other.len());
        let first = start.max(1);
        let mut diagonal = row.get(first.saturating_sub(1)).copied().unwrap_or(here);
        let mut before = here;
        if let Some(cell) = row.first_mut() {
            *cell = here;
        }
        let mut least = before;
        let rights = other.get(first.saturating_sub(1)..end).unwrap_or_default();
        let cells = row.get_mut(first..).unwrap_or_default();
        for (right, cell) in rights.iter().zip(cells) {
            let value = diagonal
                .saturating_add(usize::from(left != right))
                .min(before.saturating_add(1))
                .min(cell.saturating_add(1));
            diagonal = *cell;
            before = value;
            *cell = value;
            least = least.min(value);
        }
        // No cell of a row is less than the least of the row before, so
        // once every cell of one is over the bound, so is the end.
        if least > most {
            return None;
        }
    }
    row.last().copied().filter(|edits| *edits <= most)
}

#[cfg(test)]
mod tests;
