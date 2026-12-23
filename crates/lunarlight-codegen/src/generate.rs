//! The types of a client, written from a schema's model in each language.

use std::fmt;

use lunarlight_schema::Model;

use crate::casing::Casing;
use crate::language::Language;
use crate::reserved::Place;

mod collision;
mod layout;
mod objects;
mod open;
mod php;
mod plan;
mod python;
mod rust;
mod rust_layout;
mod shapes;
#[cfg(test)]
mod tests;
mod typescript;
mod typescript_layout;
mod width;

pub use collision::{Collided, Collision};
pub use objects::{names, objects};
pub use open::Opened;
use plan::{Asked, Descriptions, Plan};
pub use width::WIDTHS;

/// The comment each file opens with, so that a reader knows where a change
/// belongs.
pub(crate) const HEADER: &str = "Generated from a JSON Schema. Edit the schema, not this file.";

/// The widths the files of each language are laid out by, as the crate's
/// tables name them.
#[cfg(test)]
pub(crate) const LAYOUT: [(&str, usize); 4] = [
    ("RUST_WIDTH", rust_layout::WIDTH),
    ("RUST_TUPLE", rust_layout::TUPLE),
    ("RUST_DERIVE", rust_layout::DERIVE),
    ("TYPESCRIPT_WIDTH", typescript_layout::WIDTH),
];

/// The name the document's type is given where the model names it nothing.
pub(crate) const ROOT: &str = "Root";

/// The PHP namespace the classes are written in where none is asked for.
/// A class of the global namespace cannot be named as one of PHP's own
/// classes is, which a model's type may well be (`Iterator`, `Exception`).
pub(crate) const NAMESPACE: &str = "Types";

/// Writes the types of a schema's [`Model`] in one language, a file for
/// each type, as a client reads and writes the JSON the schema checks.
///
/// - **Rust**: serde. A struct for each object, an enum
///   `#[serde(tag = "...")]` for a tagged union and `#[serde(untagged)]`
///   for any other, a unit enum for a closed set of strings, and a type
///   alias for the rest. A field that may be left out is an `Option`
///   skipped where it is `None`; one that may be null is an `Option` that
///   must be there; one that may be either is an `Option` of an `Option`,
///   `None` where it is left out and `Some(None)` where it is null. A
///   whole number is as wide as its `format` says, `u32` for `uint32`,
///   and an `i64` where it says nothing of a width. A struct with
///   `additionalProperties: false` refuses a member it does not name.
///   Every path the generator writes is whole (`::std::…`,
///   `::serde::…`, `self::…`), so that no type of the model hides one.
/// - **TypeScript**: an interface for each object, a field that may be
///   left out written with `?` and one that may be null as `T | null`, and
///   a union of literals or of types for the rest. Every file imports
///   only types. An alias that names itself through aliases and unions
///   alone is `unknown`.
/// - **PHP**: a final readonly class for each object, its fields promoted
///   in its constructor, with phpstan's types where PHP's own say less; a
///   string-backed enum for a closed set of strings, and an interface for
///   a tagged union, which each variant's class implements. A field that
///   may be left out defaults to `_Unset::Unset`, so that it is told apart
///   from `null`; one named apart from the JSON carries the JSON's name in
///   `#[_Json(…)]`. Or, by [`shapes`](Self::shapes), phpstan's types of the
///   arrays `json_decode` gives.
/// - **Python**: a `dataclass` for each object, with `kw_only`, and a
///   `type` statement (Python 3.12) for the rest. A field that may be left
///   out defaults to `_UNSET`, so that it is told apart from `None`; one
///   whose name differs from the JSON's holds that in its metadata, under
///   `"json"`. A module imports the types it names for a checker alone, so
///   a reader of the annotations at run time resolves them with the
///   package's names: `typing.get_type_hints(Pet, localns=vars(package))`.
///
/// Each named type of the model is written under its name, and each type
/// written in place under one made from where it is (`Pet`'s field
/// `owner` is `PetOwner`), as is the document's type, under the root's
/// name, where the model gives it none. Every other name the generator uses
/// for itself starts with `_`, which no name made from a model's words does,
/// or is a file of its own (`mod.rs`, `index.ts`) that no type's file is
/// named as.
///
/// A description of the schema is written through [`inert`](crate::inert),
/// plain text to whatever reads a doc comment, unless
/// [`live_markdown`](Self::live_markdown) asks for its Markdown.
///
/// Rust is written as rustfmt writes it in the 2024 edition, and TypeScript
/// as Prettier writes it, each with its defaults, so that neither finds
/// a file to change: a line a name makes too wide is broken where the
/// formatter breaks it. Two marks tell a formatter to leave what follows:
/// `#[rustfmt::skip]` on the `impl` that reads an open enum, and
/// `// prettier-ignore` on a TypeScript line nested deeper than the
/// generator lays out, or named beyond ASCII.
///
/// Two names of the schema that the language writes alike, two types' in any
/// case, two fields' of one type or two values' of one closed set, are
/// refused as [`Collided`], unless [`numbered`](Self::numbered) asks for a
/// number after the second.
///
/// ```
/// use lunarlight_codegen::{Generator, Language};
/// use lunarlight_schema::Schema;
///
/// let schema = Schema::read(
///     r#"{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}"#,
/// )?;
/// let files = Generator::new(Language::TypeScript).root("Pet").files(&schema.model()?)?;
/// let paths: Vec<&str> = files.iter().map(|file| file.path()).collect();
/// assert_eq!(paths, ["index.ts", "pet.ts"]);
/// assert!(files[1].text().contains("export interface Pet {\n  name: string;\n}\n"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generator {
    language: Language,
    root: String,
    namespace: Vec<String>,
    numbered: bool,
    open: bool,
    shapes: bool,
    descriptions: Descriptions,
}

impl Generator {
    /// A generator of `language`, which names the document's type `Root`
    /// and writes PHP in the namespace `Types`.
    #[must_use]
    pub fn new(language: Language) -> Self {
        Self {
            language,
            root: ROOT.to_owned(),
            namespace: vec![NAMESPACE.to_owned()],
            numbered: false,
            open: false,
            shapes: false,
            descriptions: Descriptions::Inert,
        }
    }

    /// This generator, naming the document's type after `name` where the
    /// model names it nothing. It is cased as a type's name is.
    #[must_use]
    pub fn root(self, name: &str) -> Self {
        Self {
            root: name.to_owned(),
            ..self
        }
    }

    /// This generator, writing PHP in `namespace`: its segments, parted by
    /// `\`, each cased as a class's name is. A namespace with no segment
    /// of words is `Types`.
    #[must_use]
    pub fn namespace(self, namespace: &str) -> Self {
        let mut segments: Vec<String> = namespace
            .split('\\')
            .filter_map(|segment| Language::Php.identifier(segment, Casing::Pascal, Place::Type))
            .collect();
        if segments.is_empty() {
            segments.push(NAMESPACE.to_owned());
        }
        Self {
            namespace: segments,
            ..self
        }
    }

    /// This generator, numbering a name the language writes as it writes
    /// another: the first number from 2 that frees it, the model's own names
    /// first, so that `pet-owner` is `PetOwner` and `petOwner` is
    /// `PetOwner2`.
    ///
    /// Which of the two has the number is by the order of their names, and
    /// so can change as the schema gains a third: this is for a schema a
    /// caller reads and cannot change.
    #[must_use]
    pub fn numbered(self) -> Self {
        Self {
            numbered: true,
            ..self
        }
    }

    /// This generator, writing types that hold what a later version of the
    /// schema may say: a client of a service that is released apart from it
    /// reads an answer that holds a new variant or a new member.
    ///
    /// - A closed set of strings holds any other string: a variant
    ///   `Unrecognised` in Rust, `_Unrecognised` in TypeScript, which a
    ///   comparison with a string of the set leaves out, and `string` or
    ///   `str` beside it in PHP and Python.
    /// - A tagged union holds a value of any other tag, whole: a variant
    ///   `Unrecognised` in Rust, and a type of its own elsewhere, named after
    ///   the union (`ShapeUnrecognised`). So does an untagged union whose
    ///   every option has a key of its own, a string of a closed set or the
    ///   one member of an object, as serde writes an enum nothing tags.
    /// - A struct in Rust reads past a member it does not have, also where the
    ///   schema says there is none.
    ///
    /// A value of a tag the union has is read as that variant or not at all,
    /// so what is wrong with it is said: a type of its own carries what the
    /// union names, in `#[_Known(…)]` in PHP and its field's metadata in
    /// Python, for what reads it to go by. Any other untagged union is as it
    /// is, and so is what its options hold where two of them are one kind of
    /// JSON value: it is read by the first that takes a value, and an open
    /// one would take what another is for.
    #[must_use]
    pub fn open(self) -> Self {
        Self { open: true, ..self }
    }

    /// This generator, writing PHP as phpstan's types of the arrays
    /// `json_decode` makes of the JSON, for a client that hands those on and
    /// builds no object of them: one file, `Shapes.php`, whose interface
    /// carries a `@phpstan-type` for each type, for a class to take with
    /// `@phpstan-import-type`. The other languages write what they do
    /// without it.
    ///
    /// - An object is `array{…}` by the names the JSON has, a field that may
    ///   be left out with `?`. A member the schema allows and does not name is
    ///   no part of it, since phpstan tells the shapes of a union apart by
    ///   their tag only where each is whole.
    /// - A closed set of strings is a union of them, and a union is one of
    ///   its shapes. A number is `float|int`, as `json_decode` reads one.
    /// - What an [`open`](Self::open) type holds beside what it names has the
    ///   type `_Unrecognised`, a string no value is, so that a comparison with
    ///   one that is named leaves it out and a `match` needs its `default`.
    /// - phpstan has no type that holds itself: where types name one another
    ///   in a circle, it is `mixed` where it closes.
    #[must_use]
    pub fn shapes(self) -> Self {
        Self {
            shapes: true,
            ..self
        }
    }

    /// This generator, writing each description as its schema has it, for
    /// a caller who vouches for the schema: the Markdown of a description
    /// is read as Markdown, and is not written through
    /// [`inert`](crate::inert).
    ///
    /// What that gives up is what `inert` holds off, but for a test of the
    /// crate the types are in:
    ///
    /// - A fenced block of a description, and one indented by four spaces,
    ///   is a block of code, but in Rust: rustdoc runs each it reads as
    ///   Rust, so there the marks of a fence are written as text and the
    ///   indentation is cut short, and `cargo test` finds none.
    /// - In Python a line after `>>>` is one `doctest` runs.
    /// - A line that starts with `@` is a tag to `PHPDoc`, `JSDoc` and `TSDoc`.
    /// - A link is shown as a link, and HTML as HTML.
    ///
    /// So a schema from anywhere is never written so. The comment itself
    /// stays the generator's: a `*/`, a `"""`, a character that ends a line,
    /// a control character and one that changes the direction of text are
    /// written as [`Writer::doc`](crate::Writer::doc) writes them, and no
    /// description ends its comment or hides what follows it.
    #[must_use]
    pub fn live_markdown(self) -> Self {
        Self {
            descriptions: Descriptions::Live,
            ..self
        }
    }

    /// The language it writes.
    #[must_use]
    pub const fn language(&self) -> Language {
        self.language
    }

    /// The files of the types of `model`, in the order of their paths.
    ///
    /// # Errors
    ///
    /// [`Collided`] where the language writes two names of the model alike,
    /// with every such two, unless this generator is
    /// [`numbered`](Self::numbered).
    pub fn files(&self, model: &Model) -> Result<Vec<File>, Collided> {
        let asked = Asked {
            open: self.open,
            shapes: self.shapes && self.language == Language::Php,
            descriptions: self.descriptions,
        };
        let plan = Plan::new(model, self.language, &self.root, asked);
        if !self.numbered && !plan.collisions.is_empty() {
            return Err(Collided::new(plan.collisions));
        }
        let mut files = match self.language {
            Language::Rust => rust::files(&plan),
            Language::TypeScript => typescript::files(&plan),
            Language::Php if asked.shapes => shapes::files(&plan, &self.namespace.join("\\")),
            Language::Php => php::files(&plan, &self.namespace.join("\\")),
            Language::Python => python::files(&plan),
        };
        files.sort_by(|one, other| one.path.cmp(&other.path));
        Ok(files)
    }

    /// The files of the types of `model`, each read back by `grammar`, the
    /// language's own, before any is kept: what one cannot read is a fault
    /// of the generator, and is never written.
    ///
    /// # Errors
    ///
    /// [`Unkept::Collided`] as [`files`](Self::files) refuses a model, and
    /// [`Unkept::Unread`] for the first file `grammar` does not read, with
    /// what it says of it.
    pub fn kept(
        &self,
        model: &Model,
        mut grammar: impl FnMut(&File) -> Result<(), String>,
    ) -> Result<Vec<File>, Unkept> {
        let files = self.files(model)?;
        for file in &files {
            grammar(file).map_err(|reason| Unread::new(&file.path, &reason))?;
        }
        Ok(files)
    }
}

/// A file a [`Generator`] writes: where it goes, under the directory of
/// the types, with `/` between its parts, and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    path: String,
    text: String,
}

impl File {
    /// A file at `path` that says `text`.
    pub(crate) const fn new(path: String, text: String) -> Self {
        Self { path, text }
    }

    /// Where it goes, under the directory of the types.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What it says.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Why [`Generator::kept`] keeps no file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unkept {
    /// Two names of the schema are one in the language, so none is written.
    Collided(Collided),
    /// A file that was written is not read back.
    Unread(Unread),
}

impl Unkept {
    /// Its kind, `collided` or `unread`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Collided(collided) => collided.kind(),
            Self::Unread(unread) => unread.kind(),
        }
    }
}

impl fmt::Display for Unkept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Collided(collided) => collided.fmt(formatter),
            Self::Unread(unread) => unread.fmt(formatter),
        }
    }
}

impl std::error::Error for Unkept {}

impl From<Collided> for Unkept {
    fn from(collided: Collided) -> Self {
        Self::Collided(collided)
    }
}

impl From<Unread> for Unkept {
    fn from(unread: Unread) -> Self {
        Self::Unread(unread)
    }
}

/// A file a [`Generator`] wrote that its language's grammar did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    path: String,
    reason: String,
}

impl Unread {
    /// That the file at `path` is not read back, and what its grammar said
    /// of it: what a caller that reads back the files itself, rather than
    /// through [`Generator::kept`], refuses one with.
    ///
    /// ```
    /// use lunarlight_codegen::Unread;
    ///
    /// let unread = Unread::new("pet.py", "unexpected indent");
    /// assert_eq!(unread.to_string(), "pet.py is not read back: unexpected indent");
    /// ```
    #[must_use]
    pub fn new(path: &str, reason: &str) -> Self {
        Self {
            path: path.to_owned(),
            reason: reason.to_owned(),
        }
    }

    /// The file's path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What the grammar said of it.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Its kind, `unread`: the one fault a generator's files are refused
    /// for, the same in every language whatever the grammar said.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unread"
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} is not read back: {}", self.path, self.reason)
    }
}

impl std::error::Error for Unread {}
