//! The names of one scope, each of its own.

use std::collections::BTreeMap;
use std::fmt;

use crate::Casing;
use crate::language::Language;
use crate::reserved::Place;

mod held;
#[cfg(test)]
mod tests;

/// The names of one scope of generated code: the constants of a class, the
/// fields of a struct, the types of a module. No two of them are one name.
///
/// A generator names things after a stranger's texts, the keys of a
/// catalogue or the fields of a schema, and hands each here with what it
/// came from, its source. A call either numbers a name that is taken
/// ([`numbered`](Self::numbered)) or says what is wrong with it and takes
/// nothing ([`reported`](Self::reported)), so a generator that cannot
/// change its texts numbers, and one that can refuses them with every
/// fault named.
///
/// The two are handed different things. `numbered` is handed a name, cased
/// by its caller, and respells it where the language has to. `reported` is
/// handed the text and cases it itself, so that a text that gives no name
/// is a fault it names like the others, and it respells nothing.
///
/// - **One language, one place.** A scope is of the names of one
///   [`Place`] in one [`Language`], which decide the words no name may be.
/// - **Case.** Two names differ where the language tells them apart: by
///   every byte, but in PHP's types and functions, which PHP reads in any
///   case of ASCII, so `Pet` and `PET` are one. A scope made by
///   [`folded`](Self::folded) reads every name so, for names that are
///   PHP's methods, or files on a disk that folds case.
/// - **ASCII.** A name is ASCII letters, digits and `_`, and starts with no
///   digit. The four languages agree on no more: Rust takes `XID_Start`
///   and `XID_Continue` in NFC, Python the same and reads them in NFKC, so
///   two spellings are one name there, ECMAScript `ID_Start` and
///   `ID_Continue` as they are written, and PHP any byte above 127,
///   normalised by nothing. Which characters those are changes with the
///   version of Unicode each reader was built with, so a name beyond ASCII
///   is refused where it is numbered, and no call normalises anything.
/// - **Beyond ASCII.** A text that is reported is cased by
///   [`words`](lunarlight_named::words), which ends a word at every character that is
///   no ASCII letter or digit and leaves it out of the name. That is right
///   of a full stop, a dash or a space, in ASCII or beyond it (`…`, `’`,
///   `–`, a no-break space). A letter of any script, a number or a
///   combining mark beyond ASCII is not left out: `café` would be `caf`,
///   and `e` with U+0301 after it `cafe`. Such a text is refused, with the
///   first such character named. The letters, the numbers and the marks
///   are `lunarlight-unicode`'s tables in every language, of its one
///   version of Unicode.
/// - **Bounds.** A scope holds [`Scope::NAMES`] names and a name is
///   [`Scope::LENGTH`] bytes at most, unless [`bounded`](Self::bounded)
///   says otherwise. A name that is taken tries each number in turn, so
///   the bound on names is the bound on that work too.
/// - **Flat.** A scope does not nest. What an inner name hides differs in
///   every language and place, so a scope that held another would claim a
///   rule none of them has: the names an inner scope must stay clear of
///   are handed to [`keeping`](Self::keeping).
///
/// ```
/// use lunarlight_codegen::{Casing, Language, Place, Scope, ScopeError};
///
/// let mut scope = Scope::new(Language::Rust, Place::Member);
/// let first = scope.numbered("user_id", Casing::Snake, "user-id")?;
/// let second = scope.numbered("user_id", Casing::Snake, "userId")?;
/// assert_eq!((first.name(), second.name()), ("user_id", "user_id_2"));
/// assert_eq!(second.first(), Some("user-id"));
///
/// let refused = scope.reported("user id", Casing::Snake, "user id");
/// assert_eq!(refused.unwrap_err().first(), Some("user-id"));
/// let kept = scope.reported("Type", Casing::Snake, "Type");
/// assert_eq!(kept.unwrap_err().kind(), "reserved");
/// assert_eq!(scope.reported("a.b", Casing::Snake, "a.b")?.name(), "a_b");
/// # Ok::<(), ScopeError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    language: Language,
    place: Place,
    /// Whether two names that differ in the case of ASCII alone are one.
    folds: bool,
    /// The names the caller keeps for itself, each as the scope compares
    /// one.
    kept: Vec<String>,
    /// How many names it holds at most.
    names: usize,
    /// How many bytes a name is at most.
    length: usize,
    /// Each name taken, as the scope compares one, and the source that
    /// took it.
    taken: BTreeMap<String, String>,
}

impl Scope {
    /// How many names a scope holds where nothing else is asked for.
    pub const NAMES: usize = 1024;

    /// How many bytes a name is at most where nothing else is asked for:
    /// what a file's name is on the file systems generated code is written
    /// to.
    pub const LENGTH: usize = 255;

    /// A scope of the names of `place` in `language`, which tells two names
    /// apart as the language does there.
    #[must_use]
    pub const fn new(language: Language, place: Place) -> Self {
        let folds = matches!(
            (language, place),
            (Language::Php, Place::Type | Place::Function)
        );
        Self::made(language, place, folds)
    }

    /// A scope of the names of `place` in `language` in which two names
    /// that differ in the case of ASCII alone are one: for PHP's methods,
    /// which share a [`Place`] with the constants PHP reads as they are
    /// written, and for names that files are named after, on a disk that
    /// folds case.
    #[must_use]
    pub const fn folded(language: Language, place: Place) -> Self {
        Self::made(language, place, true)
    }

    /// An empty scope with the bounds every scope starts with.
    const fn made(language: Language, place: Place, folds: bool) -> Self {
        Self {
            language,
            place,
            folds,
            kept: Vec::new(),
            names: Self::NAMES,
            length: Self::LENGTH,
            taken: BTreeMap::new(),
        }
    }

    /// This scope, with `names` kept for the caller beside the words the
    /// language keeps: what the generated code names for itself, or the
    /// names of a scope around this one that none here may hide. One is
    /// numbered with `_` after it, and reported as reserved.
    #[must_use]
    pub fn keeping(mut self, names: &[&str]) -> Self {
        for name in names {
            let key = self.key(name);
            self.kept.push(key);
        }
        self
    }

    /// This scope, holding `names` names and a name of `length` bytes at
    /// most. The names it has are kept, also where they are more or longer.
    #[must_use]
    pub fn bounded(self, names: usize, length: usize) -> Self {
        Self {
            names,
            length,
            ..self
        }
    }

    /// The language its names are of.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// The place its names stand in.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }

    /// Whether two names that differ in the case of ASCII alone are one.
    #[must_use]
    pub const fn folds(&self) -> bool {
        self.folds
    }

    /// Takes the name that `name` gives, which `source` is cased as in
    /// `casing`, with a number after it where it is taken.
    ///
    /// The name is written as [`Language::identifier`] writes one: with
    /// `_` before a digit it starts with, and a word the language keeps as
    /// a raw identifier in Rust where one can be (`r#type`) and with `_`
    /// after it elsewhere (`class_`), as one of [`keeping`](Self::keeping)
    /// is. Where that name is taken, the number is a word of its own after
    /// it, the first from 2 that frees it, joined as `casing` joins a word:
    /// `user_id_2`, `userId2`, `UserId2`, and `V1_2` after a digit. What it
    /// yielded to is in the [`Named`].
    ///
    /// # Errors
    ///
    /// [`ScopeError::Empty`] for a name of nothing, [`ScopeError::Malformed`] for
    /// one that holds anything but ASCII letters, digits and `_`, and for
    /// any in [`Casing::Kebab`], whose `-` no language takes in a name,
    /// [`ScopeError::Full`] where the scope holds as many as it may, and
    /// [`ScopeError::Long`] where the name written is longer than a name may
    /// be. Nothing is taken then.
    pub fn numbered(
        &mut self,
        name: &str,
        casing: Casing,
        source: &str,
    ) -> Result<Named, ScopeError> {
        written(name, source)?;
        if casing == Casing::Kebab {
            return Err(ScopeError::malformed(name, source));
        }
        if self.taken.len() >= self.names {
            return Err(ScopeError::Full {
                source: source.to_owned(),
                most: self.names,
            });
        }
        let named = self.free(name, casing);
        if named.name.len() > self.length {
            return Err(ScopeError::Long {
                name: named.name,
                source: source.to_owned(),
                most: self.length,
            });
        }
        self.keep(&named.name, source);
        Ok(named)
    }

    /// Takes the name that `text` is in `casing`, for `source`, or says why
    /// it cannot be a name of the scope and takes nothing: the scope is as
    /// it was, and the next call is answered as if this one had not been
    /// made. Nothing is numbered and nothing respelled: what is wrong is
    /// the caller's to say of its texts.
    ///
    /// The text is cased here, by [`Casing::of`], so that every fault of a
    /// text is named in one place: `a.b` and `a_b` are both `a_b` in
    /// [`Casing::Snake`], and the second is refused with the first's
    /// source beside its own.
    ///
    /// # Errors
    ///
    /// The first of these that holds:
    ///
    /// - [`ScopeError::Malformed`], with the character [`held`](ScopeError::held):
    ///   the text holds a letter, a number or a combining mark beyond
    ///   ASCII, which a name would leave out.
    /// - [`ScopeError::Empty`]: the text has no word, so it gives no name.
    /// - [`ScopeError::Malformed`]: the name starts with a digit, or is in
    ///   [`Casing::Kebab`], whose `-` no language takes in a name.
    /// - [`ScopeError::Long`]: it is longer than a name may be.
    /// - [`ScopeError::Reserved`]: the language keeps the word from the place,
    ///   or the caller keeps it.
    /// - [`ScopeError::Taken`]: another source has the name, and it is the
    ///   first that took it whatever was refused since.
    /// - [`ScopeError::Full`]: the scope holds as many as it may.
    pub fn reported(
        &mut self,
        text: &str,
        casing: Casing,
        source: &str,
    ) -> Result<Named, ScopeError> {
        if let Some(held) = held::held(text) {
            return Err(ScopeError::Malformed {
                name: text.to_owned(),
                source: source.to_owned(),
                held: Some(held),
            });
        }
        let name = casing.of(text);
        if name.is_empty() {
            return Err(ScopeError::Empty {
                source: source.to_owned(),
            });
        }
        if casing == Casing::Kebab || name.starts_with(|first: char| first.is_ascii_digit()) {
            return Err(ScopeError::malformed(&name, source));
        }
        if name.len() > self.length {
            return Err(ScopeError::Long {
                name,
                source: source.to_owned(),
                most: self.length,
            });
        }
        let key = self.key(&name);
        if self.language.is_reserved(&name, self.place) || self.kept.contains(&key) {
            return Err(ScopeError::Reserved {
                name,
                source: source.to_owned(),
            });
        }
        if let Some(first) = self.taken.get(&key) {
            return Err(ScopeError::Taken {
                name,
                first: first.clone(),
                source: source.to_owned(),
            });
        }
        if self.taken.len() >= self.names {
            return Err(ScopeError::Full {
                source: source.to_owned(),
                most: self.names,
            });
        }
        self.keep(&name, source);
        Ok(Named { name, wanted: None })
    }

    /// Takes the name `name` gives as [`numbered`](Self::numbered) does,
    /// within no bound and whatever it holds: a generator's own names, made
    /// of the words of a schema that its reader bounds.
    pub(crate) fn take(&mut self, name: &str, casing: Casing, source: &str) -> Named {
        let named = self.free(name, casing);
        self.keep(&named.name, source);
        named
    }

    /// The name `name` gives, free: as it is written, or with the first
    /// number from 2 that frees it, a word after it as `casing` joins one.
    fn free(&self, name: &str, casing: Casing) -> Named {
        let first = self.spelled(name);
        let wanted = self
            .taken
            .get(&self.key(&first))
            .map(|source| (first.clone(), source.clone()));
        let mut free = first;
        // Each number makes a name of its own, so among the name and as
        // many numbers as there are names taken, one is free: the numbers
        // tried are bounded by the names held, whatever they are.
        for number in 2..=self.taken.len().saturating_add(1) {
            if !self.taken.contains_key(&self.key(&free)) {
                break;
            }
            let digits = number.to_string();
            let joined = casing.between(name, &digits);
            free = self.spelled(&format!("{name}{joined}{digits}"));
        }
        Named { name: free, wanted }
    }

    /// `name` as the language writes it in the place, and clear of the
    /// names the caller keeps by a `_` after it.
    fn spelled(&self, name: &str) -> String {
        let name = self.language.spelled(name, self.place);
        if self.kept.contains(&self.key(&name)) {
            format!("{name}_")
        } else {
            name
        }
    }

    /// `name` as the scope compares it: in lower case where it folds case.
    fn key(&self, name: &str) -> String {
        if self.folds {
            name.to_ascii_lowercase()
        } else {
            name.to_owned()
        }
    }

    /// Keeps `name` for `source`.
    fn keep(&mut self, name: &str, source: &str) {
        self.taken.insert(self.key(name), source.to_owned());
    }
}

/// Refuses a `name` that is nothing, or that holds anything but ASCII
/// letters, digits and `_`.
fn written(name: &str, source: &str) -> Result<(), ScopeError> {
    if name.is_empty() {
        return Err(ScopeError::Empty {
            source: source.to_owned(),
        });
    }
    if name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        Ok(())
    } else {
        Err(ScopeError::malformed(name, source))
    }
}

/// A name a [`Scope`] took, and what it yielded to where
/// [`Scope::numbered`] gave it a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The name, free.
    pub(crate) name: String,
    /// The name that was wanted and the source that has it, where it was
    /// taken.
    pub(crate) wanted: Option<(String, String)>,
}

impl Named {
    /// The name that was taken.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The name that was taken, given up.
    #[must_use]
    pub fn into_name(self) -> String {
        self.name
    }

    /// The name it would have had, where another source had it, so that
    /// this one has a number.
    #[must_use]
    pub fn wanted(&self) -> Option<&str> {
        self.wanted.as_ref().map(|(wanted, _)| wanted.as_str())
    }

    /// The source that has the name this one wanted.
    #[must_use]
    pub fn first(&self) -> Option<&str> {
        self.wanted.as_ref().map(|(_, first)| first.as_str())
    }
}

/// Why a [`Scope`] takes no name for a source.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScopeError {
    /// The source gives a name of nothing: it holds no word to name it by.
    Empty {
        /// The text that gives no name.
        source: String,
    },
    /// Two sources give one name.
    Taken {
        /// The name, as the second of them gives it.
        name: String,
        /// The source that has it.
        first: String,
        /// The source that has none.
        source: String,
    },
    /// The name is a word the language keeps from the scope's place, or
    /// one the caller keeps.
    Reserved {
        /// The word.
        name: String,
        /// The text that gives it.
        source: String,
    },
    /// The name is none in every language: it holds a character that is no
    /// ASCII letter, digit or `_`, it starts with a digit and is not to be
    /// respelled, or it is in kebab case. Or it is a text that was
    /// reported and holds a character beyond ASCII that a name would leave
    /// out: a letter, a number or a combining mark.
    Malformed {
        /// What was handed over as a name, or the text that was reported.
        name: String,
        /// The text that gives it.
        source: String,
        /// The first character of a reported text that a name would leave
        /// out, where that is what is wrong.
        held: Option<char>,
    },
    /// The name is longer than a name of the scope may be.
    Long {
        /// The name, as it would be written.
        name: String,
        /// The text that gives it.
        source: String,
        /// How many bytes a name may be.
        most: usize,
    },
    /// The scope holds as many names as it may.
    Full {
        /// The text that is given no name.
        source: String,
        /// How many names the scope holds.
        most: usize,
    },
}

impl ScopeError {
    /// That `name`, which `source` gives, is no name.
    fn malformed(name: &str, source: &str) -> Self {
        Self::Malformed {
            name: name.to_owned(),
            source: source.to_owned(),
            held: None,
        }
    }

    /// The name that is not taken, as it was handed over or as it would be
    /// written, and none where there is none: for a text that gives none,
    /// and where the scope is full.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Taken { name, .. }
            | Self::Reserved { name, .. }
            | Self::Malformed { name, .. }
            | Self::Long { name, .. } => Some(name),
            Self::Empty { .. } | Self::Full { .. } => None,
        }
    }

    /// The source that is given no name.
    #[must_use]
    pub fn refused(&self) -> &str {
        match self {
            Self::Empty { source }
            | Self::Taken { source, .. }
            | Self::Reserved { source, .. }
            | Self::Malformed { source, .. }
            | Self::Long { source, .. }
            | Self::Full { source, .. } => source,
        }
    }

    /// The source that has the name, where the name is taken.
    #[must_use]
    pub fn first(&self) -> Option<&str> {
        match self {
            Self::Taken { first, .. } => Some(first),
            _ => None,
        }
    }

    /// The first character of a reported text that a name would leave out,
    /// where that is why it is malformed: a letter, a number or a combining
    /// mark beyond ASCII.
    #[must_use]
    pub const fn held(&self) -> Option<char> {
        match self {
            Self::Malformed { held, .. } => *held,
            _ => None,
        }
    }

    /// The bound the name or the scope is over, where it is over one: the
    /// bytes of a name, or the names of a scope.
    #[must_use]
    pub const fn most(&self) -> Option<usize> {
        match self {
            Self::Long { most, .. } | Self::Full { most, .. } => Some(*most),
            _ => None,
        }
    }

    /// Its kind, the same in every language: `empty`, `taken`, `reserved`,
    /// `malformed`, `long` or `full`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Empty { .. } => "empty",
            Self::Taken { .. } => "taken",
            Self::Reserved { .. } => "reserved",
            Self::Malformed { .. } => "malformed",
            Self::Long { .. } => "long",
            Self::Full { .. } => "full",
        }
    }
}

impl fmt::Display for ScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { source } => write!(formatter, "`{source}` gives no name"),
            Self::Taken {
                name,
                first,
                source,
            } => write!(formatter, "`{name}` names both `{first}` and `{source}`"),
            Self::Reserved { name, source } => write!(
                formatter,
                "`{name}`, which names `{source}`, is a word that is kept"
            ),
            // A mark shows on the character before it, so the code point
            // is said too.
            Self::Malformed {
                name,
                source,
                held: Some(held),
            } => write!(
                formatter,
                "`{name}`, which names `{source}`, holds `{held}` (U+{:04X}), which no name can hold",
                u32::from(*held)
            ),
            Self::Malformed {
                name,
                source,
                held: None,
            } => {
                write!(formatter, "`{name}`, which names `{source}`, is no name")
            }
            // The name is as long as its fault, so it is left unsaid.
            Self::Long { source, most, .. } => write!(
                formatter,
                "the name of `{source}` is longer than {most} bytes"
            ),
            Self::Full { source, most } => write!(
                formatter,
                "`{source}` is one name more than the {most} a scope holds"
            ),
        }
    }
}

impl std::error::Error for ScopeError {}
