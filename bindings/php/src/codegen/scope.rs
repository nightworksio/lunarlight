//! `Lunarlight\Codegen\Scope`, the names of one scope, each of its own, the
//! `Named` it answers for a name it takes, and `Unnamed`, a source it gives
//! no name.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Casing, Language, Place};
use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{made_by_factories, thrown_by_factories};

/// The names of one scope of generated code, the constants of a class or
/// the fields of a struct, as the crate's `Scope` takes them: a name that
/// is taken is numbered, or refused with why, as each call asks.
/// `numbered()` is handed a name its caller cased, and `reported()` a text
/// that it cases itself.
///
/// A name is ASCII letters, digits and `_`, two names differ as the
/// language tells them apart in the place, and a scope holds `NAMES` names
/// of `LENGTH` bytes at most unless it is `bounded()`. `keeping()` and
/// `bounded()` each answer a new scope, which holds the names this one has.
/// A name and its source are kept out of a trace, as a writer's lines are.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Scope")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Scope {
    language: Language,
    place: Place,
    held: lunarlight_codegen::Scope,
}

#[php_impl]
impl Scope {
    /// How many names a scope holds where nothing else is asked for.
    const NAMES: i64 = 1024;

    /// How many bytes a name is at most where nothing else is asked for.
    const LENGTH: i64 = 255;

    /// A scope of the names of `place` in `language`, which tells two names
    /// apart as the language does there: by every byte, but in PHP's types
    /// and functions.
    pub fn __construct(language: Language, place: Place) -> Self {
        Self {
            language,
            place,
            held: lunarlight_codegen::Scope::new(language.read(), place.read()),
        }
    }

    /// A scope of the names of `place` in `language` in which two names
    /// that differ in the case of ASCII alone are one: for PHP's methods,
    /// and for names that files are named after.
    pub fn folded(language: Language, place: Place) -> Self {
        Self {
            language,
            place,
            held: lunarlight_codegen::Scope::folded(language.read(), place.read()),
        }
    }

    /// This scope, with `names` kept for the caller beside the words the
    /// language keeps.
    pub fn keeping(&self, names: Vec<String>) -> Self {
        let held = names.into_iter().fold(self.held.clone(), |held, name| {
            held.keeping(&[name.as_str()])
        });
        Self {
            language: self.language,
            place: self.place,
            held,
        }
    }

    /// This scope, holding `names` names and a name of `length` bytes at
    /// most.
    ///
    /// # Errors
    ///
    /// A `ValueError` where a bound is below zero.
    pub fn bounded(&self, names: i64, length: i64) -> Result<Self, PhpException> {
        Ok(Self {
            language: self.language,
            place: self.place,
            held: self.held.clone().bounded(bound(names)?, bound(length)?),
        })
    }

    /// The language its names are of.
    #[php(getter)]
    pub fn get_language(&self) -> Language {
        self.language
    }

    /// The place its names stand in.
    #[php(getter)]
    pub fn get_place(&self) -> Place {
        self.place
    }

    /// Whether two names that differ in the case of ASCII alone are one.
    #[php(getter)]
    pub fn get_folds(&self) -> bool {
        self.held.folds()
    }

    /// Takes the name that `name` gives, which `source` is cased as in
    /// `casing`, written as the language writes a name in the place, with
    /// the first number from 2 that frees it where it is taken.
    ///
    /// # Errors
    ///
    /// An `Unnamed` of kind `empty`, `malformed`, `full` or `long`, as the
    /// crate refuses the name, and nothing is taken then.
    #[php(sensitive(name, source))]
    pub fn numbered(
        &mut self,
        name: &str,
        casing: Casing,
        source: &str,
    ) -> Result<Named, PhpException> {
        let named = self.held.numbered(name, casing.read(), source);
        named
            .map(|named| Named::of(&named))
            .map_err(Unnamed::thrown)
    }

    /// Takes the name that `text` is in `casing`, for `source`, as it is:
    /// nothing is numbered and nothing respelled. The text is cased here,
    /// so `a.b` and `a_b` are one name in snake case, and the second is
    /// refused with the first's source beside its own.
    ///
    /// # Errors
    ///
    /// An `Unnamed` of the first kind that holds: `malformed` with the
    /// character it `held`, for a text that holds a letter, a number or a
    /// combining mark beyond ASCII, then `empty`, `malformed`, `long`,
    /// `reserved`, `taken` or `full`. Nothing is taken then: the scope is
    /// as it was, and the next call is answered as if this one had not
    /// been made.
    #[php(sensitive(text, source))]
    pub fn reported(
        &mut self,
        text: &str,
        casing: Casing,
        source: &str,
    ) -> Result<Named, PhpException> {
        let named = self.held.reported(text, casing.read(), source);
        named
            .map(|named| Named::of(&named))
            .map_err(Unnamed::thrown)
    }
}

/// `bound` as the crate counts one.
///
/// # Errors
///
/// A `ValueError` where it is below zero.
fn bound(bound: i64) -> Result<usize, PhpException> {
    let counted = usize::try_from(bound).ok();
    counted.ok_or(bound).map_err(no_bound)
}

/// The `ValueError` of `bound`, which is below zero. It is cold and passed
/// by its name, so a bound that holds makes nothing of it.
#[cold]
pub(crate) fn no_bound(bound: i64) -> PhpException {
    failure::value_error(format!("a bound is a whole number from 0, not {bound}"))
}

/// A name a `Scope` took, and what it yielded to where it was numbered.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Named")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Debug, Clone, Default)]
pub struct Named {
    name: String,
    wanted: Option<String>,
    first: Option<String>,
}

#[php_impl]
impl Named {
    /// The name that was taken.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// The name it would have had, where another source had it, and null
    /// where it has no number.
    #[php(getter)]
    pub fn get_wanted(&self) -> Option<String> {
        self.wanted.clone()
    }

    /// The source that has the name this one wanted.
    #[php(getter)]
    pub fn get_first(&self) -> Option<String> {
        self.first.clone()
    }
}

impl Named {
    /// The crate's `named`.
    fn of(named: &lunarlight_codegen::Named) -> Self {
        Self {
            name: named.name().to_owned(),
            wanted: named.wanted().map(str::to_owned),
            first: named.first().map(str::to_owned),
        }
    }
}

/// A source a `Scope` gives no name, and why, by its kind: `empty`, `taken`,
/// `reserved`, `malformed`, `long` or `full`.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Codegen\\Unnamed")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct Unnamed(lunarlight_codegen::ScopeError);

/// A source of nothing that gives no name, which PHP never makes of a final
/// class of an extension with no constructor.
impl Default for Unnamed {
    fn default() -> Self {
        Self(lunarlight_codegen::ScopeError::Empty {
            source: String::new(),
        })
    }
}

#[php_impl]
impl Unnamed {
    /// Its kind, the same in every language.
    pub fn kind(&self) -> &'static str {
        self.0.kind()
    }

    /// The name that is not taken, as it was handed over or as it would be
    /// written, and null where there is none.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// The source that is given no name.
    #[php(getter)]
    pub fn get_source(&self) -> String {
        self.0.refused().to_owned()
    }

    /// The source that has the name, where the name is taken.
    #[php(getter)]
    pub fn get_first(&self) -> Option<String> {
        self.0.first().map(str::to_owned)
    }

    /// The bound the name or the scope is over, where it is over one.
    #[php(getter)]
    pub fn get_most(&self) -> Option<usize> {
        self.0.most()
    }

    /// The first character of a reported text that a name would leave
    /// out, where that is why it is malformed.
    #[php(getter)]
    pub fn get_held(&self) -> Option<String> {
        self.0.held().map(String::from)
    }
}

impl Unnamed {
    /// The crate's refusal, to be thrown.
    fn thrown(refusal: lunarlight_codegen::ScopeError) -> PhpException {
        super::thrown(refusal, Self)
    }
}

/// A source given no name turns into the problem its reader sees, under the
/// code the caller gives it, as the crate explains it, with its message as
/// the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unnamed {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.0, code))
    }
}
