//! How much of three texts is merged.

/// How much a merge of texts takes on: the lines of one text, and the lines
/// by which a side differs from the base.
///
/// The difference between two texts is found by the shortest list of lines
/// left out and put in, and the work and the memory of finding it grow with
/// the square of that list's length. So the length is bounded on its own,
/// beside the lines of a text, and texts past a bound are refused with the
/// bound named. Nothing coarser is tried in their place: a merge that
/// quietly matched fewer lines would report conflicts the texts do not
/// have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    lines: usize,
    edits: usize,
}

impl Limits {
    /// The limits a caller gets unless it sets its own, which hold a file a
    /// person or a generator writes:
    ///
    /// - 65 536 lines of one text;
    /// - 2 048 lines left out and put in between the base and one side,
    ///   which is found within some seventeen megabytes at the most.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lines: 65_536,
            edits: 2_048,
        }
    }

    /// The same limits, merging texts of at most `lines` lines each.
    #[must_use]
    pub const fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The same limits, merging a side that differs from the base by at
    /// most `edits` lines: those of the base it leaves out and those it
    /// puts in, counted together, in the shortest such list there is.
    #[must_use]
    pub const fn edits(mut self, edits: usize) -> Self {
        self.edits = edits;
        self
    }

    /// The most lines of one text that are merged.
    #[must_use]
    pub const fn most_lines(self) -> usize {
        self.lines
    }

    /// The most lines a side may differ from the base by.
    #[must_use]
    pub const fn most_edits(self) -> usize {
        self.edits
    }
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_is_set_by_its_name_and_answered_by_most() {
        let limits = Limits::new().lines(3).edits(5);
        assert_eq!((limits.most_lines(), limits.most_edits()), (3, 5));
        let default = Limits::default();
        assert_eq!(default, Limits::new());
        assert_eq!(
            (default.most_lines(), default.most_edits()),
            (65_536, 2_048)
        );
    }
}
