//! `Lunarlight\Codegen\Generator`, the `File`s it writes, and `Unread`, a
//! file its language's grammar did not read back. What it refuses a schema
//! for is `collided`'s and `shown`'s.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_codegen::GenerateError;
use lunarlight_schema::{Limits, Model, Schema};

use super::{Collided, Language, Shown};
use crate::asked::Asked;
use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{made_by_factories, thrown_by_factories};

/// Writes the types of a schema in one language, a file for each type, as
/// a client reads and writes the JSON the schema checks: serde's structs
/// and enums in Rust, interfaces in TypeScript, final readonly classes with
/// phpstan's types in PHP and dataclasses in Python. A field that may be
/// left out is told apart from one that may be null in each. Each change
/// answers a new generator, as the crate's does.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Generator")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Generator {
    language: Language,
    generator: lunarlight_codegen::Generator,
}

#[php_impl]
impl Generator {
    /// A generator of `language`, which names the document's type `Root`
    /// and writes PHP in the namespace `Types`.
    pub fn __construct(language: Language) -> Self {
        Self {
            language,
            generator: lunarlight_codegen::Generator::new(language.read()),
        }
    }

    /// The language it writes.
    #[php(getter)]
    pub fn get_language(&self) -> Language {
        self.language
    }

    /// Each `format` that names how wide a whole number is, with the Rust
    /// type a number of it is held in, as a pair: `int` and `uint` alone
    /// are a machine's own, held in 64 bits. A generator reads a width from
    /// these, and whoever holds a schema to the formats a client is written
    /// from reads the names from them.
    pub fn widths() -> Vec<Vec<String>> {
        lunarlight_codegen::WIDTHS
            .iter()
            .map(|(format, held)| vec![(*format).to_owned(), (*held).to_owned()])
            .collect()
    }

    /// This generator, naming the document's type after `name` where the
    /// schema names it nothing. It is cased as a type's name is.
    pub fn root(&self, name: &str) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().root(name),
        }
    }

    /// This generator, writing PHP in `namespace`: its segments, parted by
    /// `\`, each cased as a class's name is. A namespace with no segment of
    /// words is `Types`.
    pub fn namespace(&self, namespace: &str) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().namespace(namespace),
        }
    }

    /// This generator, numbering a name its language writes as it writes
    /// another, rather than refusing the schema: the first number from 2
    /// that frees it, for a schema a caller reads and cannot change.
    pub fn numbered(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().numbered(),
        }
    }

    /// This generator, writing types that hold what a later version of the
    /// schema may say, as `lunarlight-codegen`'s `open` says it.
    pub fn open(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().open(),
        }
    }

    /// This generator, writing PHP as phpstan's types of the arrays
    /// `json_decode` gives, and Python as types of the dicts `json.loads`
    /// does, as `lunarlight-codegen`'s `shapes` says it.
    pub fn shapes(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().shapes(),
        }
    }

    /// This generator, writing shapes, in Python also of a schema that holds
    /// a secret, as `lunarlight-codegen`'s `shapes_with_secrets` says it.
    pub fn shapes_with_secrets(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().shapes_with_secrets(),
        }
    }

    /// This generator, writing a field that may be left out as what its
    /// schema's `default` says, as `lunarlight-codegen`'s `defaults` says it.
    pub fn defaults(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().defaults(),
        }
    }

    /// This generator, writing Rust with one `Option` for a field that may be
    /// left out or null, as `lunarlight-codegen`'s `single_option` says it.
    pub fn single_option(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().single_option(),
        }
    }

    /// This generator, writing Rust with the fields of a tagged union's
    /// variant in the variant, as `lunarlight-codegen`'s `fields_in_place`
    /// says it.
    pub fn fields_in_place(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().fields_in_place(),
        }
    }

    /// This generator, writing each description as its schema has it and
    /// not as plain text, as `lunarlight-codegen`'s `live_markdown` says it:
    /// for a caller who vouches for the schema, since a line from `@` is
    /// then a tag and a link a link. In Rust a description still holds no
    /// block of code, so no test of it is run.
    pub fn live_markdown(&self) -> Self {
        Self {
            language: self.language,
            generator: self.generator.clone().live_markdown(),
        }
    }

    /// The files of the types of the schema `documents` hold, each a name
    /// and its text, read from the one `entry` names, or from the first,
    /// in the order of their paths. A name PHP keeps as an integer key is
    /// read as its digits. The documents are kept out of a trace, as a
    /// schema's examples may hold anything. `secret` names the keyword that
    /// marks a secret, and none is marked where it is null.
    ///
    /// # Errors
    ///
    /// A `Collided` where the language writes two names of the schema alike
    /// and this generator does not number them, a `Shown` where it writes
    /// shapes of a schema that holds a secret, a `ValueError` where the
    /// language is not Rust, TypeScript, PHP or Python, or the documents are
    /// not a schema, which says why and where as the schema crate does, and a
    /// `TypeError` where a document's text is no string.
    #[php(sensitive(documents))]
    pub fn files(
        &self,
        documents: &ZendHashTable,
        entry: Option<&str>,
        secret: Option<&str>,
    ) -> Result<Vec<File>, PhpException> {
        let model = model(documents, entry, secret)?;
        let files = self.generator.files(&model).map_err(unkept)?;
        Ok(files.iter().map(File::of).collect())
    }

    /// The files of `files()`, each read back by `grammar`, the language's
    /// own, before any is kept: it is handed each `File`, and answers null
    /// where it reads it, or what it says of one it does not.
    ///
    /// # Errors
    ///
    /// An `Unread` for the first file `grammar` does not read, what
    /// `files()` throws, a `TypeError` where `grammar` is no callable or
    /// answers neither null nor a string, and what `grammar` throws, as it
    /// is.
    #[php(sensitive(documents))]
    pub fn kept(
        &self,
        documents: &ZendHashTable,
        grammar: &Zval,
        entry: Option<&str>,
        secret: Option<&str>,
    ) -> Result<Vec<File>, PhpException> {
        let asked = Asked::of(grammar, "a grammar is a callable that is handed a File")?;
        let model = model(documents, entry, secret)?;
        let kept = self.generator.kept(&model, |file| {
            match asked.ask(&File::of(file), said, "a grammar answers null or a string") {
                Said::Read => Ok(()),
                Said::Unread(reason) => Err(reason),
            }
        });
        let kept = asked.answered(kept)?;
        kept.map(|files| files.iter().map(File::of).collect())
            .map_err(unkept)
    }
}

/// Why there is no file, to be thrown: a `ValueError` where the generator's
/// language is one no types are written in, as it was handed wrong. A reason PHP has no class for is an
/// `Error` that names it, which no build of the extension's own crate makes.
fn unkept(unkept: GenerateError) -> PhpException {
    let kind = unkept.kind();
    let mut thrown = None;
    if let GenerateError::Unwritten(_) = &unkept {
        thrown = Some(failure::value_error(unkept.to_string()));
    }
    if let GenerateError::Unread(unread) = &unkept {
        thrown = Some(super::thrown(unread.clone(), Unread));
    }
    if let GenerateError::Shown(shown) = &unkept {
        thrown = Some(super::thrown(shown.clone(), Shown));
    }
    if let GenerateError::Collided(collided) = unkept {
        thrown = Some(Collided::thrown(collided));
    }
    thrown.ok_or(kind).unwrap_or_else(failure::uncased)
}

/// What a grammar said of a file. Once anything failed as it was asked,
/// no file is asked of again, and each is taken as read: what failed is
/// thrown in place of the files.
#[derive(Default)]
enum Said {
    /// It answered null: it reads the file.
    #[default]
    Read,
    /// It answered what it says of a file it does not read.
    Unread(String),
}

/// What a grammar said of a file, as it answered: null or a string, and
/// none where it is neither.
fn said(answer: &Zval) -> Option<Said> {
    if answer.is_null() {
        Some(Said::Read)
    } else {
        answer.str().map(|reason| Said::Unread(reason.to_owned()))
    }
}

/// The model of the schema `documents` hold, read from the one `entry`
/// names, or from the first, within the schema crate's own limits, with
/// what the keyword `secret` marks a secret.
///
/// # Errors
///
/// A `TypeError` where a document's text is no string, and a `ValueError`
/// where it is not UTF-8 or the documents are not a schema.
pub(super) fn model(
    documents: &ZendHashTable,
    entry: Option<&str>,
    secret: Option<&str>,
) -> Result<Model, PhpException> {
    let mut texts = Vec::with_capacity(documents.len());
    for (name, text) in documents {
        let read = match text.str() {
            Some(text) => Ok(text),
            None if text.is_string() => Err(failure::value_error("a document's text is not UTF-8")),
            None => Err(failure::type_error("a document's text is a string")),
        };
        texts.push((name.to_string(), read?));
    }
    let named: Vec<(&str, &str)> = texts
        .iter()
        .map(|(name, text)| (name.as_str(), *text))
        .collect();
    let entry = entry.or_else(|| named.first().map(|(name, _)| *name));
    let (entry, limits) = (entry.unwrap_or_default(), Limits::new());
    let schema = match secret {
        Some(secret) => Schema::read_marking(entry, &named, limits, secret),
        None => Schema::read_all(entry, &named, limits),
    };
    let model = schema.and_then(|schema| schema.model());
    model.map_err(|refused| {
        failure::value_error(format!("the documents are not a schema: {refused}"))
    })
}

/// A file a `Generator` writes: where it goes, under the directory of the
/// types, with `/` between its parts, and what it says. What it says is a
/// method's answer rather than a property, as it holds the schema's
/// descriptions and examples.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\File")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Debug, Clone, Default)]
pub struct File {
    path: String,
    text: String,
}

#[php_impl]
impl File {
    /// Where it goes, under the directory of the types.
    #[php(getter)]
    pub fn get_path(&self) -> String {
        self.path.clone()
    }

    /// What it says.
    pub fn text(&self) -> String {
        self.text.clone()
    }
}

impl File {
    /// The crate's `file`.
    fn of(file: &lunarlight_codegen::File) -> Self {
        Self {
            path: file.path().to_owned(),
            text: file.text().to_owned(),
        }
    }
}

/// A file a `Generator` wrote that its language's grammar did not read
/// back, and what the grammar said of it: a fault of the generator, never
/// of the schema, so no file was kept.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Codegen\\Unread")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct Unread(lunarlight_codegen::Unread);

/// A file of no path read back by nothing, which PHP never makes of a
/// final class of an extension with no constructor.
impl Default for Unread {
    fn default() -> Self {
        Self(lunarlight_codegen::Unread::new("", ""))
    }
}

#[php_impl]
impl Unread {
    /// The file's path.
    #[php(getter)]
    pub fn get_path(&self) -> String {
        self.0.path().to_owned()
    }

    /// What the grammar said of it.
    pub fn reason(&self) -> String {
        self.0.reason().to_owned()
    }

    /// Its kind, `unread`: the one fault a generator's files are refused
    /// for, the same in every language whatever the grammar said.
    pub fn kind(&self) -> &'static str {
        self.0.kind()
    }
}

/// A file not read back turns into the problem its reader sees, under the
/// code the caller gives it, as the crate explains it, with its message as
/// the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unread {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.0, code))
    }
}
