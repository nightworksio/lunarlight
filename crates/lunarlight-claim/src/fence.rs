//! The number a claim is held under.

use std::fmt;

/// The number a claim is held under, one higher each time it is taken, so
/// that a holder that lost its claim and does not know it can be told from
/// the one that has it.
///
/// A lock alone cannot stop such a holder: it looked, it was the holder,
/// its machine slept, and it writes. What it writes to can. Whoever keeps
/// the guarded thing keeps the highest fence it saw with it, and takes a
/// write only where [`follows`](Self::follows) says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fence(u64);

impl Fence {
    /// The first holder's.
    pub const FIRST: Self = Self(1);

    /// The highest that is read: the highest whole number every language
    /// and every JSON reader holds exactly.
    pub const MOST: u64 = 9_007_199_254_740_991;

    /// The fence `text` writes, as [`Display`](fmt::Display) writes one, in
    /// decimal with no sign and no zero before it; `None` where it is none.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let number = decimal(text)?;
        (1..=Self::MOST).contains(&number).then_some(Self(number))
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Whether a write that carries this fence may follow one that carried
    /// `last`: where it is as high, or higher, or none was carried before.
    ///
    /// ```
    /// use lunarlight_claim::Fence;
    ///
    /// let (old, new) = (Fence::read("7"), Fence::read("8"));
    /// assert!(new.is_some_and(|new| new.follows(old)));
    /// assert!(!old.is_some_and(|old| old.follows(new)));
    /// ```
    #[must_use]
    pub fn follows(self, last: Option<Self>) -> bool {
        last.is_none_or(|last| last <= self)
    }

    /// The one after it.
    pub(crate) const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl fmt::Display for Fence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The number `text` writes in the one way a number is written here.
pub(crate) fn decimal(text: &str) -> Option<u64> {
    let number: u64 = text.parse().ok()?;
    (number.to_string() == text).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fence_is_read_as_it_is_written_and_in_no_other_way() {
        for text in ["1", "17", "9007199254740991"] {
            assert_eq!(Fence::read(text).unwrap().to_string(), text);
        }
        for text in ["", "0", "01", "+1", "-1", " 1", "1.", "9007199254740992"] {
            assert_eq!(Fence::read(text), None, "{text:?}");
        }
        assert_eq!(Fence::read("1"), Some(Fence::FIRST));
        assert_eq!(Fence::FIRST.next().get(), 2);
    }

    #[test]
    fn a_write_follows_one_of_its_own_fence_or_a_lower_one() {
        let [one, two] = [1, 2].map(Fence);
        assert!(one.follows(None));
        assert!(two.follows(Some(one)));
        assert!(two.follows(Some(two)));
        assert!(!one.follows(Some(two)));
    }
}
