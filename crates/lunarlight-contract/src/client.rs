//! A client of the contract in each language `lunarlight-codegen` writes:
//! the types, by its generator, and the operations beside them.

use std::collections::BTreeMap;

use lunarlight_codegen::{Casing, Generator, Language, Opened, Place, Quote, Style, inert, names};

use crate::contract::Contract;
use crate::error::{Error, Kind};
use crate::media::{EVENTS, EVERY, JSON};
use crate::operation::{Form, Held, Operation, Piece, Refusal, pieces};

pub(crate) mod keyed;
mod php;
mod python;
mod rust;
#[cfg(test)]
mod tests;
mod typescript;

/// The comment each file of the operations opens with, so that a reader
/// knows where a change belongs.
const HEADER: &str =
    "Generated from an API's contract. Edit what describes the API, not this file.";

/// The PHP namespace a client is written in where none is asked for.
const NAMESPACE: &str = "Contract";

/// A file of a client: where it goes, under the client's directory, with
/// `/` between its parts, and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Source {
    /// Where it goes.
    pub path: String,
    /// What it says.
    pub text: String,
}

/// Writes a client of a [`Contract`] in one language: the types of the
/// contract under `types/` (`Types/` in PHP), as `lunarlight-codegen`'s
/// [`Generator`] writes them, and its operations beside them, each a
/// function that takes its path's parameters, its query's and its body,
/// sends the request, and answers what the service answered, read as its
/// type.
///
/// The client sends through what the caller gives it, so that it names no
/// HTTP library of its own:
///
/// - **Rust**: `mod.rs`, `client.rs` and `types/`. A `Client` over a
///   `Transport` the caller implements, whose `send` returns
///   `impl Future + Send`; each operation an `async fn`. The bodies are
///   read and written by `serde_json`, which the types' `serde` derives
///   are for.
/// - **TypeScript**: `client.ts` and `types/`. A `Client` of the service's
///   address, which sends through `fetch`, or a function of its shape.
/// - **PHP**: `Client.php`, `Transport.php`, `ClientError.php`,
///   `Json.php` and `Types/`, in one namespace (`Contract` unless another
///   is asked for) and the types in its `Types`. A `Client` over a
///   `Transport` the caller implements. `Json` reads and writes the
///   types by their constructors: each parameter's type as PHP declares
///   it, or as phpstan reads it in the constructor's doc, and its name in
///   the JSON as `#[_Json]` gives it.
/// - **Python**: `__init__.py`, `client.py` and `types/`. A `Client` over
///   a `Transport` the caller gives, of `typing.Protocol`. The types are
///   read by their annotations, resolved with the package's names, and
///   their fields' `"json"` names.
///
/// A function of an operation of one success answers its type, and takes
/// any status of `2xx` as that success. One of several answers which it
/// answered with and on which status: an enum of a variant for each in
/// Rust, named by the status's reason (`Ok`, `Accepted`, or `Status207`
/// for one of none), an object of its `status` and its `body` in
/// TypeScript, a list of the two keyed alike in PHP, and a tuple of the
/// two in Python. A status of `2xx` it names none of is an error, as any
/// other status is: an error that holds the status and the body, an RFC
/// 9457 problem as Moth answers one.
/// A parameter of the query that is repeated is a list of texts, each
/// written as a pair of its own, `?tag=a&tag=b`: a slice in Rust, an
/// array in TypeScript, a `list<string>` in PHP and a `list[str]` in
/// Python, empty or left out where it may be.
///
/// A body or an answer that is a list is one of its type in each
/// language: a slice taken and a `Vec` answered in Rust, a `readonly`
/// array taken and an array answered in TypeScript, a `list<Note>` in
/// PHP, which declares an `array` and checks each item's class as it is
/// written and read, and a `list[Note]` in Python. An answer that is no
/// list, or holds an item that is not of its type, is refused as any
/// answer not of its type is.
///
/// A contract [`guarded_by`](Contract::guarded_by) a credential has a
/// client that holds one its caller gives it, and sends it on each
/// operation but a public one, in its header: a `Credential` in Rust,
/// which a `Request` holds and whose `header` the transport writes, and
/// text in the rest, which the client puts in the headers it sends. None
/// prints it: Rust's `Debug` and PHP's `var_dump` show it as
/// `[REDACTED]`, TypeScript holds it in a private field, and Python's
/// `repr` leaves it out.
///
/// A problem an operation [`refuses`](Operation::refuses) with is told
/// apart by its code: each client names every code of the contract, as an
/// enum `Refusal` in Rust, PHP and Python and a union of strings in
/// TypeScript, and an error of a problem whose `code` is one the operation
/// names holds it: `Error::Refused` in Rust and the error's `refusal`
/// in the rest. Any other error holds the status and the body alone.
///
/// An operation that is [`retired`](Operation::retired) is marked as each
/// language marks one, with since when, the day it goes and what follows
/// it: `#[deprecated]` in Rust, `@deprecated` in TypeScript,
/// `#[\Deprecated]` in PHP and the function's docstring in Python, whose
/// `warnings.deprecated` a Python before 3.13 has not. So a caller's own
/// tools say so before the route is gone.
///
/// An operation that is [`keyed`](Operation::keyed) has an argument of its
/// own for the `Idempotency-Key`, one that is always given where each request
/// names one, and may be left out where a request may. It is the client's
/// `IdempotencyKey`, which holds no text a header does not carry. No function
/// makes one up, as a request is sent again by the key it was sent by first:
/// the caller makes one, with `IdempotencyKey`'s `random`, or `from_random`
/// of bytes it drew itself in Rust, and keeps it.
///
/// A value of a path's parameter or of a query is written as RFC 3986
/// writes a text it holds as itself: every byte but a letter, a digit and
/// `-._~` escaped.
///
/// An answer that is not of its type is refused, which one that holds a
/// variant or a word added since is too, unless the client is
/// [`open`](Self::open).
///
/// What the contract says of an operation is plain text to whatever reads a
/// client's comments, in each language: nothing in it ends its comment, is
/// run as a test of the client's, or is a link or a tag. So a client may be
/// written from a document somebody else wrote.
///
/// ```
/// use lunarlight_contract::{Client, Contract, Language, Operation};
///
/// let contract = Contract::new().with(Operation::delete("forget note", "/notes/{id}"))?;
/// let files = Client::new(Language::Python).files(&contract)?;
/// let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
/// assert_eq!(paths, ["__init__.py", "client.py", "types/__init__.py"]);
/// assert!(files[1].text.contains("def forget_note(self, id: str) -> None:"));
/// # Ok::<(), lunarlight_contract::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    language: Language,
    namespace: String,
    numbered: bool,
    open: bool,
}

impl Client {
    /// A writer of a client in `language`, which writes PHP in the
    /// namespace `Contract`.
    #[must_use]
    pub fn new(language: Language) -> Self {
        Self {
            language,
            namespace: NAMESPACE.to_owned(),
            numbered: false,
            open: false,
        }
    }

    /// This writer, writing PHP in `namespace`, its segments parted by `\`
    /// and each written as PHP names a class.
    #[must_use]
    pub fn namespace(self, namespace: &str) -> Self {
        Self {
            namespace: namespace.to_owned(),
            ..self
        }
    }

    /// This writer, numbering a name of a type, a field or a value that the
    /// language writes as it writes another, as
    /// [`Generator::numbered`] does, rather than refusing the contract: for
    /// one a caller reads and cannot change.
    #[must_use]
    pub fn numbered(self) -> Self {
        Self {
            numbered: true,
            ..self
        }
    }

    /// This writer, for a client that is released apart from its service: it
    /// takes an answer that holds a word or a variant the contract does not
    /// name, as [`Generator::open`] writes the types for it, and still
    /// refuses one of a variant it does name that is not made as it says.
    #[must_use]
    pub fn open(self) -> Self {
        Self { open: true, ..self }
    }

    /// The files of the client of `contract`, in the order of their paths.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Language`] where the language is none of
    /// [`Generator::LANGUAGES`], [`Kind::Namespace`] where PHP is written and a
    /// segment of the namespace is not written as PHP names a class, and
    /// [`Kind::Collided`] where two names of its types are written alike and
    /// this writer is not [`numbered`](Self::numbered).
    pub fn files(&self, contract: &Contract) -> Result<Vec<Source>, Error> {
        let language = self.language;
        if !Generator::LANGUAGES.contains(&language) {
            return Err(Error::new(Kind::Language, language.name()));
        }
        let namespaced = language == Language::Php;
        if namespaced
            && !self.namespace.split('\\').all(|segment| {
                Language::Php
                    .identifier(segment, Casing::Pascal, Place::Type)
                    .is_some_and(|written| written == segment)
            })
        {
            return Err(Error::new(Kind::Namespace, &self.namespace));
        }
        let types = format!("{}\\Types", self.namespace);
        let mut generator = Generator::new(language).namespace(&types);
        if self.numbered {
            generator = generator.numbered();
        }
        if self.open {
            generator = generator.open();
        }
        let generated = contract
            .model()
            .map_or_else(|| Ok(Vec::new()), |model| generator.files(model))
            .map_err(|unkept| Error::new(Kind::Collided, &unkept.to_string()))?;
        let directory = if namespaced { "Types" } else { "types" };
        let mut files: Vec<Source> = generated
            .iter()
            .map(|file| Source {
                path: format!("{directory}/{}", file.path()),
                text: file.text().to_owned(),
            })
            .collect();
        let written = contract
            .model()
            .map(|model| names(model, language))
            .unwrap_or_default();
        let carrier = contract.carrier();
        let mut refused: Vec<&Refusal> = Vec::new();
        for refusal in contract.operations().iter().flat_map(Operation::refusals) {
            if !refused.iter().any(|named| named.code == refusal.code) {
                refused.push(refusal);
            }
        }
        let calls: Vec<Call<'_>> = contract
            .operations()
            .iter()
            .map(|operation| Call::new(operation, &written, carrier.is_some()))
            .collect();
        files.extend(match language {
            Language::TypeScript => {
                let model = contract.model();
                let opened = model.filter(|_| self.open).map(Opened::of);
                typescript::files(
                    &calls,
                    model,
                    opened.as_ref(),
                    generated.is_empty(),
                    carrier,
                    &refused,
                )
            }
            Language::Php => {
                let classes: Vec<String> = generated
                    .iter()
                    .filter_map(|file| file.path().strip_suffix(".php"))
                    .map(|class| format!("{types}\\{class}"))
                    .collect();
                php::files(
                    &calls,
                    &self.namespace,
                    &classes,
                    self.open,
                    contract.model(),
                    carrier,
                    &refused,
                )
            }
            Language::Python => {
                python::files(&calls, generated.is_empty(), self.open, carrier, &refused)
            }
            _ => rust::files(&calls, generated.is_empty(), carrier, &refused),
        });
        files.sort_by(|one, other| one.path.cmp(&other.path));
        Ok(files)
    }
}

/// One operation, as a client's function calls it: its template in
/// pieces, and its parameters in the order a function takes them, the
/// path's, the query's that are required, the body, the key each request is
/// named by, the query's that may be left out, and the key where it may be.
struct Call<'c> {
    operation: &'c Operation,
    pieces: Vec<Piece<'c>>,
    /// Each parameter of the path, by its name.
    path: Vec<&'c str>,
    /// Each parameter of the query that is required, by its name.
    required: Vec<&'c str>,
    /// Each parameter of the query that may be left out, by its name.
    optional: Vec<&'c str>,
    /// Each parameter of the query that is given as many times as it has
    /// texts, by its name.
    repeated: Vec<&'c str>,
    /// The type of the body, or of each item of it where it is a list, by
    /// the name the language writes it by.
    body: Option<String>,
    /// Whether the body is a list.
    body_listed: bool,
    /// What it answers with on each status of success, in their order, and
    /// then on each status it declines a request on.
    answers: Vec<Answered<'c>>,
    /// Whether it is sent with the contract's credential.
    guarded: bool,
}

/// What an operation answers with on one status, as a client reads it.
struct Answered<'c> {
    status: u16,
    /// The type, by its name in the contract and the name the language
    /// writes it by, where it answers with a body: the type of each item
    /// where it answers with a list.
    answer: Option<(&'c str, String)>,
    /// How it answers with its body.
    form: Form,
    /// Whether it answers with a list.
    listed: bool,
    /// The content type of the file it answers with, where it answers
    /// with a file of one.
    media: Option<&'c str>,
}

impl<'c> Call<'c> {
    /// The call of `operation`, whose types the language writes by the
    /// names `written` gives each of the contract's, of a contract that is
    /// `guarded` by a credential or not.
    fn new(operation: &'c Operation, written: &BTreeMap<String, String>, guarded: bool) -> Self {
        let pieces = operation.path.as_ref().map_or_else(Vec::new, pieces);
        let path = pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Parameter(name) => Some(*name),
                Piece::Text(_) => None,
            })
            .collect();
        let named = |required: bool| {
            operation
                .query
                .iter()
                .filter(|query| query.required == required)
                .map(|query| query.name.as_str())
                .collect()
        };
        let written = |name: &String| written.get(name).unwrap_or(name).clone();
        Self {
            operation,
            pieces,
            path,
            required: named(true),
            optional: named(false),
            repeated: operation
                .query
                .iter()
                .filter(|query| query.repeated)
                .map(|query| query.name.as_str())
                .collect(),
            body: operation.body.as_ref().map(written),
            body_listed: operation.body_carried.is_list(),
            answers: operation
                .successes
                .iter()
                .map(|success| Answered {
                    status: success.status,
                    answer: success
                        .answer
                        .as_ref()
                        .map(|name| (name.as_str(), written(name))),
                    form: success.form,
                    listed: success.listed,
                    media: success.content_type(),
                })
                .chain(operation.declined.iter().map(|declined| Answered {
                    status: declined.status,
                    answer: Some((declined.answer(), written(&declined.answer))),
                    form: Form::Json,
                    listed: false,
                    media: None,
                }))
                .collect(),
            guarded: guarded && !operation.public,
        }
    }

    /// What it answers with where it answers on one status, which a client
    /// takes any success as; and nothing where it answers on several,
    /// which a client tells apart by their status.
    fn single(&self) -> Option<&Answered<'c>> {
        match self.answers.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Whether it declines a request with an answer, which a client tells
    /// from a problem of the same status.
    fn declines(&self) -> bool {
        !self.operation.declined.is_empty()
    }

    /// The type of each event's data, by its name in the contract and the
    /// name the language writes it by, where it answers with a stream of
    /// events, which a client hands over unread.
    fn events(&self) -> Option<&(&'c str, String)> {
        self.single()
            .filter(|single| single.form == Form::Events)
            .and_then(|single| single.answer.as_ref())
    }

    /// Where a client holds the file it answers with, where it answers
    /// with one.
    fn file(&self) -> Option<Held> {
        match self.single()?.form {
            Form::File(held) => Some(held),
            Form::Json | Form::Events => None,
        }
    }

    /// Whether a client hands its answer over unread: a stream of events,
    /// or a file it streams.
    fn streamed(&self) -> bool {
        self.events().is_some() || self.file() == Some(Held::Stream)
    }

    /// The content type of the file it answers with, where it answers
    /// with a file of one, which a client asks for.
    fn media(&self) -> Option<&'c str> {
        self.single().and_then(|single| single.media)
    }

    /// The media type it accepts in its answer: the content type of its
    /// file, or any where its file is of any.
    fn accept(&self) -> &'c str {
        if self.events().is_some() {
            EVENTS
        } else if self.file().is_some() {
            self.media().unwrap_or(EVERY)
        } else {
            JSON
        }
    }

    /// Whether it answers with a body on any status.
    fn answered(&self) -> bool {
        self.answers
            .iter()
            .any(|answered| answered.answer.is_some())
    }

    /// Whether the parameter of its query `name` is given as many times as
    /// it has texts.
    fn repeated(&self, name: &str) -> bool {
        self.repeated.contains(&name)
    }

    /// Whether it reads a query.
    fn queried(&self) -> bool {
        !self.operation.query.is_empty()
    }

    /// The name of each parameter of its query, in the order they were
    /// given.
    fn queries(&self) -> impl Iterator<Item = &'c str> {
        self.operation.query.iter().map(|query| query.name.as_str())
    }
}

/// What a client says of `operation` where it is going: since when it is
/// deprecated and, where each is said, when it goes, what follows it and
/// where that is explained. Each language says that it is deprecated in a
/// way of its own, and `plain` writes where the last two are for it: as
/// [`inert`] does where its tools read Markdown.
fn going(operation: &Operation, plain: impl Fn(&str) -> String) -> Option<String> {
    let retirement = operation.retirement()?;
    let since = format!("since {}", retirement.since());
    let sunset = retirement.sunset().map(|at| format!("gone at {at}"));
    let successor = retirement
        .successor()
        .map(|target| format!("{} follows it", plain(target)));
    let documentation = retirement
        .documentation()
        .map(|target| format!("explained at {}", plain(target)));
    let said = [Some(since), sunset, successor, documentation];
    Some(said.into_iter().flatten().collect::<Vec<_>>().join("; "))
}

/// What the function of `operation` does, and what it says of its
/// `Idempotency-Key`: nothing where neither is said.
///
/// The first is whoever's contract it is, which may be read of a document from
/// anywhere, so it is written [`inert`], as a description of a type is: no
/// test for rustdoc to run, no link, no tag and no picture.
fn what(operation: &Operation) -> Option<String> {
    let doc = operation.doc.as_deref().map(inert);
    let said: Vec<&str> = [doc.as_deref(), keyed::said(operation)]
        .into_iter()
        .flatten()
        .collect();
    (!said.is_empty()).then(|| said.join("\n\n"))
}

/// The doc of the function of `operation`, with what `mark` makes of what
/// is said of one that is going below it: nothing where neither is said.
fn doc(operation: &Operation, mark: impl Fn(String) -> String) -> Option<String> {
    let going = going(operation, inert).map(mark);
    let what = what(operation);
    let docs: Vec<&str> = [&what, &going]
        .into_iter()
        .filter_map(Option::as_deref)
        .collect();
    (!docs.is_empty()).then(|| docs.join("\n\n"))
}

/// `name` as `language` names it in `casing` at `place`. A name of the
/// contract holds a word, as the contract checked as it took it, so the
/// name is never left without one.
fn named(language: Language, name: &str, casing: Casing, place: Place) -> String {
    language
        .identifier(name, casing, place)
        .unwrap_or_else(|| name.to_owned())
}

/// `text` as a string literal of `language`, in the quotes its types are
/// written in: single in PHP, as its tools write one, and double in the
/// rest, as theirs do.
fn literal(language: Language, text: &str) -> String {
    let style = if language == Language::Php {
        Style::default().prefer(Quote::Single)
    } else {
        Style::default()
    };
    language.literal(text, style)
}
