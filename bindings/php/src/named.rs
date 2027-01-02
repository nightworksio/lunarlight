//! `Lunarlight\Named\…`: the known name a misspelt one most likely meant,
//! and a name split into its words and written in a case, over the crate.
//!
//! A tool that refuses a name it does not know helps most by saying which
//! known name was meant. Every count is of characters, as the crate counts
//! them, and every text is read as UTF-8 with each piece that is none as
//! U+FFFD; the name answered is the one `known` holds, as it writes it.

mod casing;

use std::borrow::Cow;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use crate::identity::Classes;
use crate::number::{count, whole};
use crate::{calling, failure, php};

// A language of `codegen` takes a casing to write an identifier in.
#[cfg(feature = "codegen")]
pub(crate) use casing::Casing;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<Budget>()
        .identity_class::<Nearest>()
}

/// Registers `Casing`, an enum whose cases have a method, when PHP starts
/// the extension (`cases`).
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    casing::startup()
}

/// How many edits a misspelt name may be from a known one and still be
/// taken for it: one edit for every `lettersPerEdit` characters of the
/// misspelt name, and never fewer than `fewest`, or, as `adding()` makes
/// one, that share and `fewest` together.
#[php_class]
#[php(name = "Lunarlight\\Named\\Budget")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Budget(lunarlight_named::Budget);

#[php_impl]
impl Budget {
    /// The fewest edits `standard()` allows any name.
    const FEWEST: i64 = 1;
    /// How many characters of a name each further edit of `standard()`
    /// takes.
    const LETTERS_PER_EDIT: i64 = 3;

    /// One edit, or one for every three characters of a longer name: a
    /// slip in a short name, and a few in a long one, but not a name that
    /// shares only some of its letters.
    pub fn standard() -> Self {
        Self(lunarlight_named::Budget::STANDARD)
    }

    /// A budget of `fewest` edits, or one for every `letters` characters of
    /// the misspelt name where that is more. A `letters` of 0 allows no
    /// share of the length, and `fewest` edits alone.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is below zero.
    pub fn of(fewest: i64, letters: i64) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_named::Budget::new(
            count(fewest, "a budget")?,
            count(letters, "a budget")?,
        )))
    }

    /// A budget of `fewest` edits, and one more for every `letters`
    /// characters of the misspelt name. A `letters` of 0 adds nothing.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is below zero.
    pub fn adding(fewest: i64, letters: i64) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_named::Budget::adding(
            count(fewest, "a budget")?,
            count(letters, "a budget")?,
        )))
    }

    /// The fewest edits it allows any name.
    pub fn fewest(&self) -> i64 {
        whole(self.0.fewest())
    }

    /// How many characters of a name each further edit takes, or 0 where
    /// the length allows none.
    pub fn letters_per_edit(&self) -> i64 {
        whole(self.0.letters_per_edit())
    }

    /// Whether the share of the length is added to the fewest, or allowed
    /// in its place where it is more.
    pub fn adds(&self) -> bool {
        self.0.adds()
    }

    /// How many edits it allows `name`, counted from its characters.
    #[php(sensitive(name))]
    pub fn allows(&self, name: BinarySlice<u8>) -> i64 {
        whole(self.0.allows(&text(name.into())))
    }
}

/// The known name a misspelt one most likely meant: `newcode` is
/// `newCode`, `tress` is `trees`.
#[php_class]
#[php(name = "Lunarlight\\Named\\Nearest")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Nearest;

#[php_impl]
impl Nearest {
    /// The name of `known` that `name` most likely meant, within what
    /// `budget` allows `name`, the standard budget where none is given, or
    /// `null` where no name is that near, as the crate's `nearest` finds
    /// it. The name is answered as `known` writes it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `known` is no iterable or a known name is not a
    /// string, and what `known` throws as it is walked.
    #[php(sensitive(name, known))]
    pub fn to(
        name: BinarySlice<u8>,
        known: &Zval,
        budget: Option<&Budget>,
    ) -> Result<Option<Binary<u8>>, PhpException> {
        let budget = budget.map_or(lunarlight_named::Budget::STANDARD, |budget| budget.0);
        let known = php::walked(known, "the known names are an iterable")?;
        let bytes = |name: &Zval| php::bytes(name).map(<[u8]>::to_vec);
        let written = calling::array(&known, |known| {
            known.values().map(bytes).collect::<Option<Vec<_>>>()
        });
        let written = written
            .flatten()
            .ok_or_else(|| failure::type_error("a known name is a string"))?;
        let read: Vec<Cow<'_, str>> = written.iter().map(|bytes| text(bytes)).collect();
        let found =
            lunarlight_named::nearest(&text(name.into()), read.iter().map(AsRef::as_ref), budget);
        // The crate answers one of the names it was handed, so the one
        // it is is found by where it is, and answered as PHP wrote it.
        let at = found.and_then(|found| {
            read.iter()
                .position(|name| std::ptr::eq(name.as_ref(), found))
        });
        Ok(at
            .and_then(|at| written.get(at))
            .map(|bytes| Binary::from(bytes.clone())))
    }

    /// How many characters must be inserted, removed or replaced to make
    /// `one` into `other`: their Levenshtein distance, in characters. Case
    /// counts: `a` and `A` are one edit apart.
    #[php(sensitive(one, other))]
    pub fn edits(one: BinarySlice<u8>, other: BinarySlice<u8>) -> i64 {
        whole(lunarlight_named::edits(
            &text(one.into()),
            &text(other.into()),
        ))
    }

    /// The edits between `one` and `other` as `edits` counts them, where
    /// they are at most `most`, or `null` where they are more, in work that
    /// grows with `most` and not with the square of the length.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `most` is below zero.
    #[php(sensitive(one, other))]
    pub fn within(
        one: BinarySlice<u8>,
        other: BinarySlice<u8>,
        most: i64,
    ) -> Result<Option<i64>, PhpException> {
        let most = count(most, "a bound on edits")?;
        let one: Vec<char> = text(one.into()).chars().collect();
        let other: Vec<char> = text(other.into()).chars().collect();
        Ok(lunarlight_named::within(&one, &other, most).map(whole))
    }
}

/// `bytes` as the crate reads a text.
fn text(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}
