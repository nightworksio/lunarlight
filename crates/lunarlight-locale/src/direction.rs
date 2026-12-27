//! Which way a language is written, from its script.

use crate::{Tag, cldr};

/// Which way a text is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// From left to right.
    Ltr,
    /// From right to left.
    Rtl,
}

impl Direction {
    /// Both directions.
    pub const ALL: [Self; 2] = [Self::Ltr, Self::Rtl];

    /// Its name, as HTML's `dir`, CSS's `direction` and Unicode
    /// `MessageFormat` 2's `u:dir` write it: `ltr` or `rtl`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }
}

lunarlight_named::named!(Direction);

impl Tag {
    /// Which way the language is written: as its script is, which is the
    /// tag's own or the one [`maximize`](Tag::maximize) finds likely. `ar`
    /// and `pa-PK` are written from right to left, as are `ar-Arab` and
    /// `und-IL`, and `pa`, `ar-Latn` and `en` from left to right.
    ///
    /// CLDR's script metadata says which scripts are written from right to
    /// left. A tag whose script cannot be told, as `x-ours` and a language
    /// CLDR knows nothing of, is written from left to right, since an answer
    /// is needed and that is what a page assumes without one.
    ///
    /// ```
    /// use lunarlight_locale::{Direction, Tag};
    ///
    /// assert_eq!("he".parse::<Tag>()?.direction(), Direction::Rtl);
    /// assert_eq!("az-Latn".parse::<Tag>()?.direction(), Direction::Ltr);
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    #[must_use]
    pub fn direction(&self) -> Direction {
        let most = self.maximize();
        let script = most.as_ref().ok().and_then(Tag::script).or(self.script());
        if script.is_some_and(cldr::is_rtl) {
            Direction::Rtl
        } else {
            Direction::Ltr
        }
    }
}

#[cfg(test)]
mod tests;
