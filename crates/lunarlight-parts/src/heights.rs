//! The heights of a list's rows, and the sums of them.

/// How many times the rows are paired: each level of sums is half as long
/// as the one below it, and the highest is one number.
pub(crate) const LEVELS: usize = 20;

/// The heights of rows, with the sums of every two, of every two of those,
/// and so on up.
///
/// Where a row is and which row is at a place are read by passing each
/// level once. There are always as many levels, so neither takes longer in
/// a long list than in a short one, and no loop here asks when to stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heights {
    /// The heights, then the sums, the lowest first.
    levels: Vec<Vec<u64>>,
}

impl Heights {
    /// The heights `rows`, of which there are at most two to the power of
    /// [`LEVELS`].
    pub(crate) fn new(rows: Vec<u64>) -> Self {
        let mut levels = Vec::with_capacity(LEVELS.saturating_add(1));
        let mut lowest = rows;
        for _ in 0..LEVELS {
            let sums = lowest
                .chunks(2)
                .map(|two| two.iter().fold(0, |sum: u64, one| sum.saturating_add(*one)))
                .collect();
            levels.push(std::mem::replace(&mut lowest, sums));
        }
        levels.push(lowest);
        Self { levels }
    }

    /// The height of the row at `at`.
    pub(crate) fn of(&self, at: usize) -> u64 {
        let rows = self.levels.first();
        rows.and_then(|rows| rows.get(at)).copied().unwrap_or(0)
    }

    /// The height of all the rows.
    pub(crate) fn total(&self) -> u64 {
        let highest = self.levels.last();
        highest.and_then(|sum| sum.first()).copied().unwrap_or(0)
    }

    /// Gives the row at `at` the height `height`.
    pub(crate) fn set(&mut self, at: usize, height: u64) {
        let old = self.of(at);
        let mut at = at;
        for level in &mut self.levels {
            if let Some(sum) = level.get_mut(at) {
                *sum = sum.saturating_sub(old).saturating_add(height);
            }
            at /= 2;
        }
    }

    /// The height of the rows before `at`: how far down it starts.
    pub(crate) fn before(&self, at: usize) -> u64 {
        let mut at = at;
        let mut sum: u64 = 0;
        for level in &self.levels {
            if at % 2 == 1 {
                let left = level.get(at.saturating_sub(1)).copied();
                sum = sum.saturating_add(left.unwrap_or(0));
            }
            at /= 2;
        }
        sum
    }

    /// The row `offset` is in, or the last where it is past them all. A row
    /// starts at its own top and ends just before the next one's.
    pub(crate) fn at(&self, offset: u64) -> usize {
        let mut at: usize = 0;
        let mut rest = offset;
        for level in self.levels.iter().rev() {
            at = at.saturating_mul(2);
            let right = at.saturating_add(1);
            let left = level.get(at).copied().unwrap_or(0);
            if rest >= left && right < level.len() {
                rest = rest.saturating_sub(left);
                at = right;
            }
        }
        at
    }
}
