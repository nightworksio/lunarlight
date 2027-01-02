//! The types of a client, written from a schema's model in each language.

use std::fmt;

use lunarlight_schema::Model;

use crate::Casing;
use crate::language::Language;
use crate::reserved::Place;

mod collision;
mod hidden;
mod hiding;
mod layout;
mod objects;
mod open;
mod php;
mod plan;
mod preset;
mod python;
mod rust;
mod rust_layout;
mod secret;
mod shapes;
#[cfg(test)]
mod tests;
mod typescript;
mod typescript_layout;
mod width;

pub use collision::{Collided, Collision};
pub use objects::{Objects, named_objects, names};
pub use open::Opened;
use plan::{Asked, Descriptions, Plan, Shapes};
use rust::Styled;
pub use secret::Shown;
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
///   Or, by [`shapes`](Self::shapes), a `TypedDict` for each object.
///
/// What the model marks as a [secret](lunarlight_schema::Type::Secret),
/// which [`Schema::read_marking`](lunarlight_schema::Schema::read_marking)
/// reads by a keyword of its caller's, is in no printed form of a type:
///
/// - In Rust and TypeScript it is a `_Secret`, which shows `[REDACTED]` in a
///   `Debug`, a string or a log and hands its value over where it is asked
///   to `expose` it. Rust writes it in the JSON as what it is. TypeScript
///   has types alone, so what reads the JSON makes a `_Secret` of each value a type
///   says is one, and `_exposed` gives back the value to send.
/// - In Python a field that holds one anywhere is in no `repr`, and in PHP it
///   is `[REDACTED]` in `var_dump` and `print_r`. Both are
///   the value itself to whatever reads the field, so what goes over every
///   field by itself prints it: `dataclasses.asdict` and `vars` in Python,
///   `var_export`, `json_encode` and a cast to an array in PHP.
/// - An error of reading says nothing of one. In Rust that holds for every
///   type that holds a secret at any depth, so such an error says no more
///   than that; a named list, map or tuple of secrets is a struct of one
///   field, and no alias, to hold to it. In PHP no parameter that holds one
///   is in a trace. The other languages have no reader here: one of the
///   caller's own is to say of such a field where it is, and not what.
/// - A value an open union was not generated with is taken for a secret
///   where any type is one, as nothing marks what it holds.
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
    asked: Asked,
    styled: Styled,
}

impl Generator {
    /// Each language it writes types in, in the order of their names. Of
    /// any other it writes no file: [`files`](Self::files) is
    /// [`GenerateError::Unwritten`].
    pub const LANGUAGES: [Language; 4] = [
        Language::Php,
        Language::Python,
        Language::Rust,
        Language::TypeScript,
    ];

    /// A generator of `language`, which names the document's type `Root`
    /// and writes PHP in the namespace `Types`.
    #[must_use]
    pub fn new(language: Language) -> Self {
        Self {
            language,
            root: ROOT.to_owned(),
            namespace: vec![NAMESPACE.to_owned()],
            numbered: false,
            asked: Asked::default(),
            styled: Styled::default(),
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
        let asked = Asked {
            open: true,
            ..self.asked
        };
        Self { asked, ..self }
    }

    /// This generator, writing types of what a reader of the JSON gives, for
    /// a client that hands that on and builds no object of it. Rust and
    /// TypeScript write what they do without it.
    ///
    /// PHP is written as phpstan's types of the arrays `json_decode` makes:
    /// one file, `Shapes.php`, whose interface carries a `@phpstan-type` for
    /// each type, for a class to take with `@phpstan-import-type`.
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
    ///
    /// Python is written as types of the dicts `json.loads` makes: a
    /// `TypedDict` for each object, by the names the JSON has, in a module of
    /// its own as a `dataclass` is.
    ///
    /// - A field that may be left out is `NotRequired`, and a member the
    ///   schema allows and does not name is no part of it.
    /// - Where a class can hold no member of a name, as `api-key` and `class`
    ///   are none, the type is made by a call of `TypedDict`.
    /// - What an open union holds beside what it names is a
    ///   `dict[str, Any]`.
    ///
    /// An array and a dict print whole whatever holds them, so a model that
    /// holds a secret is refused as [`Shown`], unless
    /// [`shapes_with_secrets`](Self::shapes_with_secrets) asks for it in
    /// Python.
    #[must_use]
    pub fn shapes(self) -> Self {
        let asked = Asked {
            shapes: self.asked.shapes.max(Shapes::Safe),
            ..self.asked
        };
        Self { asked, ..self }
    }

    /// This generator, writing [`shapes`](Self::shapes), in Python also of a
    /// model that holds a secret, for a client whose every answer is a dict.
    ///
    /// A dict still prints whole, so each such type says so in its doc, with
    /// the fields to leave out, and three names are beside them:
    ///
    /// - `_HIDDEN` has the paths of the secrets in each type, at any depth, by
    ///   the name of the type. A tagged union is there by its own name, and
    ///   each of its variants by the variant's too, which is its type's
    ///   `__name__`: a tag says which variant a value is only within its
    ///   union.
    /// - `_redacted(name, value)` is a copy of a value of the type `name` to
    ///   print, with `[REDACTED]` in place of each secret. Where a value is
    ///   none of its type and a secret may be in it, all of it is.
    /// - `_hiding(name, value)` holds the value in a dict that prints as that
    ///   copy does, in a log, an exception or whatever holds it, and is else
    ///   the dict it is: read, compared, pickled and written as JSON as the
    ///   value. Each dict and list read out of it hides its own, and so does
    ///   what is put in it later. A text read out of it prints, and so does
    ///   `dict(held)`, which is plain.
    ///
    /// Both take the text that is shown, as `marker`. Both hide a marked member
    /// by its name too, wherever it turns up in the value, as a service that is
    /// newer than the client may send it in a place the schema does not say.
    ///
    /// PHP's shapes are types for phpstan alone, with no such copy beside
    /// them, so there a model that holds a secret is refused all the same.
    #[must_use]
    pub fn shapes_with_secrets(self) -> Self {
        let asked = Asked {
            shapes: Shapes::WithSecrets,
            ..self.asked
        };
        Self { asked, ..self }
    }

    /// This generator, writing a field that may be left out as what its
    /// schema's `default` says where it is, rather than as left out: by
    /// serde's `default` in Rust, the field's own in Python and PHP, and in
    /// its doc, after `@default`, in TypeScript, whose interfaces hold no
    /// value.
    ///
    /// Whoever reads the value cannot tell a field left out from one that
    /// says its default, and Rust writes each in the JSON. A `default` that
    /// the field's type does not hold is passed over, and so is one that is a
    /// list or an object of something, and one of a union, of any value or
    /// of a secret: such a field is as it is without this. So is every field
    /// of [`shapes`](Self::shapes), which are the JSON as it came.
    #[must_use]
    pub fn defaults(self) -> Self {
        let asked = Asked {
            defaults: true,
            ..self.asked
        };
        Self { asked, ..self }
    }

    /// This generator, writing Rust with one `Option` for a field that may be
    /// left out or null: both are read as `None`, which is written by leaving
    /// the field out.
    ///
    /// Without it such a field is an `Option` of an `Option`, for a service
    /// to which a null says to clear what is there. The other languages
    /// write what they do without it.
    #[must_use]
    pub fn single_option(self) -> Self {
        let styled = Styled {
            single: true,
            ..self.styled
        };
        Self { styled, ..self }
    }

    /// This generator, writing Rust with the fields of a tagged union's
    /// variant in the variant, `Circle { radius: f64 }`, rather than in a
    /// struct of its own. The other languages write what they do without it.
    ///
    /// serde refuses a member it does not know for a whole enum or for none
    /// of it, so one is refused only where every variant has
    /// `additionalProperties: false`. An [`open`](Self::open) union keeps a
    /// struct for each variant, which is what it is read as.
    #[must_use]
    pub fn fields_in_place(self) -> Self {
        let styled = Styled {
            within: true,
            ..self.styled
        };
        Self { styled, ..self }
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
        let asked = Asked {
            descriptions: Descriptions::Live,
            ..self.asked
        };
        Self { asked, ..self }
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
    /// [`GenerateError::Unwritten`] where the language is none of
    /// [`LANGUAGES`](Self::LANGUAGES). [`GenerateError::Collided`] where it writes
    /// two names of the model alike, with every such two, unless this
    /// generator is [`numbered`](Self::numbered), and [`GenerateError::Shown`] where
    /// it writes [`shapes`](Self::shapes) and the model holds a secret, which
    /// Python's may by [`shapes_with_secrets`](Self::shapes_with_secrets).
    pub fn files(&self, model: &Model) -> Result<Vec<File>, GenerateError> {
        let write: fn(&Self, Plan, bool) -> Vec<File> = match self.language {
            Language::Rust => |asked, plan, _| rust::files(&plan, asked.styled),
            Language::TypeScript => |_, plan, _| typescript::files(&plan),
            Language::Php => |asked, plan, shaped| {
                let namespace = asked.namespace.join("\\");
                if shaped {
                    shapes::files(&plan, &namespace)
                } else {
                    php::files(&plan, &namespace)
                }
            },
            Language::Python => |_, plan, shaped| python::files(plan, shaped),
            unwritten @ (Language::Go | Language::Java | Language::Swift) => {
                return Err(GenerateError::Unwritten(unwritten));
            }
        };
        let shaped = matches!(self.language, Language::Php | Language::Python);
        let asked = Asked {
            shapes: if shaped {
                self.asked.shapes
            } else {
                Shapes::Unasked
            },
            ..self.asked
        };
        let shaped = asked.shapes > Shapes::Unasked;
        let told = asked.shapes == Shapes::WithSecrets && self.language == Language::Python;
        let plan = Plan::new(model, self.language, &self.root, asked);
        if !self.numbered && !plan.collisions.is_empty() {
            return Err(Collided::new(plan.collisions).into());
        }
        if shaped && !told && plan.secret {
            return Err(Shown::new(secret::secretive(&plan)).into());
        }
        let mut files = write(self, plan, shaped);
        files.sort_by(|one, other| one.path.cmp(&other.path));
        Ok(files)
    }

    /// The files of the types of `model`, each read back by `grammar`, the
    /// language's own, before any is kept: what one cannot read is a fault
    /// of the generator, and is never written.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] as [`files`](Self::files) refuses a model, and
    /// [`GenerateError::Unread`] for the first file `grammar` does not read, with
    /// what it says of it.
    pub fn kept(
        &self,
        model: &Model,
        mut grammar: impl FnMut(&File) -> Result<(), String>,
    ) -> Result<Vec<File>, GenerateError> {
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

/// Why a [`Generator`] gives no file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GenerateError {
    /// The language is one no types are written in, so none are:
    /// [`Generator::LANGUAGES`] has those that are.
    Unwritten(Language),
    /// Two names of the schema are one in the language, so none is written.
    Collided(Collided),
    /// A type that holds a secret is asked for as a shape, which would print
    /// it, so none is written.
    Shown(Shown),
    /// A file that was written is not read back.
    Unread(Unread),
}

impl GenerateError {
    /// Its kind, `unwritten`, `collided`, `shown` or `unread`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unwritten(_) => "unwritten",
            Self::Collided(collided) => collided.kind(),
            Self::Shown(shown) => shown.kind(),
            Self::Unread(unread) => unread.kind(),
        }
    }
}

impl fmt::Display for GenerateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unwritten(language) => {
                write!(formatter, "no types are written in {}", language.name())
            }
            Self::Collided(collided) => collided.fmt(formatter),
            Self::Shown(shown) => shown.fmt(formatter),
            Self::Unread(unread) => unread.fmt(formatter),
        }
    }
}

impl std::error::Error for GenerateError {}

impl From<Collided> for GenerateError {
    fn from(collided: Collided) -> Self {
        Self::Collided(collided)
    }
}

impl From<Shown> for GenerateError {
    fn from(shown: Shown) -> Self {
        Self::Shown(shown)
    }
}

impl From<Unread> for GenerateError {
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
