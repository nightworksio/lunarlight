//! The names of what is within one type, as they are taken.

use crate::Casing;
use crate::language::Language;
use crate::reserved::Place;
use crate::scope::Scope;

/// A name as it is taken among a struct's members or an enum's variants.
pub(in crate::generate) struct Name {
    /// The name, free.
    pub(in crate::generate) name: String,
    /// The name that was wanted, and the text that has it, where it was
    /// taken.
    pub(super) wanted: Option<(String, String)>,
}

/// The names of the members of one struct, or the variants of one enum, as
/// they are taken: a [`Scope`] of them, which numbers one that is taken.
pub(in crate::generate) struct Members {
    scope: Scope,
}

impl Members {
    /// Members of `place` in `language`, none of which may be one of
    /// `reserved`.
    pub(in crate::generate) fn new(language: Language, place: Place, reserved: &[&str]) -> Self {
        Self {
            scope: Scope::new(language, place).keeping(reserved),
        }
    }

    /// The fields of a struct in `language`, none of which may be one of
    /// `reserved`: members, and in PHP the parameters of a constructor
    /// that promotes them.
    pub(in crate::generate) fn fields(language: Language, reserved: &[&str]) -> Self {
        let place = match language {
            Language::Php => Place::Variable,
            Language::Rust
            | Language::TypeScript
            | Language::Python
            | Language::Go
            | Language::Java
            | Language::Swift => Place::Member,
        };
        Self::new(language, place, reserved)
    }

    /// The name of a field `text` names, in the casing the language names
    /// a field in: the JSON's own in TypeScript, which any text can be.
    pub(in crate::generate) fn take(&mut self, text: &str, fallback: &str) -> Name {
        match self.scope.language() {
            Language::TypeScript => Name {
                name: text.to_owned(),
                wanted: None,
            },
            Language::Rust | Language::Python => self.take_cased(text, fallback, Casing::Snake),
            Language::Go => self.take_cased(text, fallback, Casing::Pascal),
            Language::Php | Language::Java | Language::Swift => {
                self.take_cased(text, fallback, Casing::Camel)
            }
        }
    }

    /// The name `text` gives in `casing`, or `fallback`, a word, gives
    /// where it holds no word, free among those taken: as it is, or with
    /// the first number from 2 that frees it.
    pub(in crate::generate) fn take_cased(
        &mut self,
        text: &str,
        fallback: &str,
        casing: Casing,
    ) -> Name {
        let mut cased = casing.of(text);
        if cased.is_empty() {
            cased = casing.of(fallback);
        }
        let named = self.scope.take(&cased, casing, text);
        Name {
            name: named.name,
            wanted: named.wanted,
        }
    }
}
