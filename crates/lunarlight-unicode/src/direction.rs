//! Which way a text is read.

/// Which way a text is read: the base direction a paragraph runs in, which
/// a language's script gives it and the Bidi classes of its characters are
/// read within.
///
/// Here, beside the tables those classes are read from, so a component
/// that only lays a text out takes this crate and not a language's whole
/// data. `lunarlight-locale` answers it for a language, and `lunarlight-parts`
/// lays a page's parts out by it.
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

    /// The direction whose name is `name`, where one is. Names are compared
    /// as they are written, case included, as an attribute's value is.
    ///
    /// Written here rather than by `lunarlight-named`'s macro, since this
    /// crate names no other.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|direction| direction.name() == name)
    }
}

#[cfg(test)]
mod tests;
