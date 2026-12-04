//! Whether the subtags of a tag exist.

use crate::{Tag, TagError, registry};

impl Tag {
    /// Asks the IANA registry whether each subtag exists, as RFC 5646 (2.2.9)
    /// calls a tag valid.
    ///
    /// A deprecated subtag exists. What an extension holds is its own, and
    /// what is for private use is nobody else's, so neither is looked at.
    ///
    /// # Errors
    ///
    /// [`TagError::Unregistered`], with the first subtag that does not exist.
    pub fn validate(&self) -> Result<(), TagError> {
        let one = [
            ("language", self.language()),
            ("script", self.script()),
            ("region", self.region()),
        ];
        let variants = self.variants().map(|variant| ("variant", variant));
        let unknown = one
            .into_iter()
            .filter_map(|(kind, subtag)| Some((kind, subtag?)))
            .chain(variants)
            .find(|(kind, subtag)| !registry::is_registered(kind, &subtag.to_ascii_lowercase()))
            .map(|(_, subtag)| subtag);
        match unknown.or_else(|| self.stray_extlang()) {
            Some(subtag) => Err(TagError::Unregistered {
                subtag: subtag.to_owned(),
            }),
            None => Ok(()),
        }
    }

    /// The extended language, when it is not one of this tag's language.
    fn stray_extlang(&self) -> Option<&str> {
        self.extlang().filter(|extlang| {
            !self
                .language()
                .is_some_and(|language| registry::extends(language, extlang))
        })
    }
}
