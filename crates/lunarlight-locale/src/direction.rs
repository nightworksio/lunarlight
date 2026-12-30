//! Which way a language is written, from its script.

use lunarlight_unicode::Direction;

use crate::{Tag, cldr};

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
