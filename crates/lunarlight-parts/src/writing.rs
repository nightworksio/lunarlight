//! The language a text is in, and the way it runs.

use lunarlight_unicode::Direction;

use crate::Attribute;
use crate::attribute::has;

/// What is known of the text of one element. A page holds texts of more
/// than one language, a translation beside its source, and each element
/// says its own: a screen reader picks its voice by it (WCAG 2.2, 3.1.2,
/// Language of Parts), and punctuation falls on the side it belongs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Writing {
    /// It is in the language `language` names, a BCP 47 tag, which runs so.
    Known {
        /// The language's tag, such as `ar` or `en-GB`.
        language: String,
        /// The way it runs, which `lunarlight_locale`'s `Tag::direction`
        /// answers for a tag.
        direction: Direction,
    },
    /// Nobody said: a name or a message a person wrote. The browser tells
    /// the direction by its first letter.
    Unknown,
}

impl Writing {
    /// The element's `lang` and `dir`. An empty `lang` says that the
    /// language is not known, where none would say it is the page's.
    #[must_use]
    pub fn attributes(&self) -> Vec<Attribute> {
        let (language, direction) = match self {
            Self::Known {
                language,
                direction,
            } => (language.as_str(), direction.name()),
            Self::Unknown => ("", "auto"),
        };
        vec![has("lang", language), has("dir", direction)]
    }
}
