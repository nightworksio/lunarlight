//! One route of the contract: its method, its template, the query it reads,
//! the type of its body and what it answers with on success.

use lunarlight_codegen::words;
use lunarlight_http::{Keyed, PathTemplate, Retirement};
use lunarlight_typed::{Described, Typed, Types};

use crate::error::{Error, Kind};
use crate::media::{EVERY, FILE};
use crate::rules::Ruling;

mod declined;

pub use declined::Declined;

/// The content types of a file of any: the bytes of anything, and the
/// range of every type.
const ANY: [&str; 2] = [FILE, EVERY];

/// A method an operation is called with: each one `OpenAPI` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Method {
    /// `GET`.
    Get,
    /// `PUT`.
    Put,
    /// `POST`.
    Post,
    /// `DELETE`.
    Delete,
    /// `OPTIONS`.
    Options,
    /// `HEAD`.
    Head,
    /// `PATCH`.
    Patch,
    /// `TRACE`.
    Trace,
}

impl Method {
    /// Every method, in the order `OpenAPI` lists a path's operations.
    pub const ALL: [Self; 8] = [
        Self::Get,
        Self::Put,
        Self::Post,
        Self::Delete,
        Self::Options,
        Self::Head,
        Self::Patch,
        Self::Trace,
    ];

    /// The method as a request writes it, in upper case.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Post => "POST",
            Self::Delete => "DELETE",
            Self::Options => "OPTIONS",
            Self::Head => "HEAD",
            Self::Patch => "PATCH",
            Self::Trace => "TRACE",
        }
    }

    /// The method as `OpenAPI` keys a path's operation by it, in lower
    /// case.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Put => "put",
            Self::Post => "post",
            Self::Delete => "delete",
            Self::Options => "options",
            Self::Head => "head",
            Self::Patch => "patch",
            Self::Trace => "trace",
        }
    }
}

/// A parameter of an operation's query: a text, there or not, or texts
/// given as many times as there are, `?tag=a&tag=b`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub(crate) name: String,
    pub(crate) required: bool,
    pub(crate) repeated: bool,
}

impl Query {
    /// Its name, as the query writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether a request always gives it, once at least where it is
    /// repeated.
    #[must_use]
    pub const fn required(&self) -> bool {
        self.required
    }

    /// Whether a request gives it as many times as it has texts of it.
    #[must_use]
    pub const fn repeated(&self) -> bool {
        self.repeated
    }
}

/// How an operation's body of a type is answered.
///
/// ```
/// use lunarlight_contract::{Form, Operation, Typed};
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#;
/// }
///
/// let follow = Operation::get("follow notes", "/notes/events").streams::<Note>(200);
/// let success = &follow.successes()[0];
/// assert_eq!((success.answer(), success.form()), (Some("Note"), Form::Events));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// JSON of the type, which a client reads whole.
    Json,
    /// A stream of server-sent events, each one's data JSON of the type,
    /// which a client hands over unread to the code that reads it: how
    /// heartbeats and resuming are read is the caller's own.
    Events,
    /// A file of any content type, of no type of the contract's, which a
    /// client holds as [`Held`] says.
    File(Held),
}

/// How many values of its type a body is: one, or a list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carried {
    /// One value.
    One,
    /// A list, each item a value.
    List,
}

impl Carried {
    /// A list where `listed`, and one value where not.
    pub(crate) const fn of(listed: bool) -> Self {
        if listed { Self::List } else { Self::One }
    }

    /// Whether it is a list.
    pub(crate) const fn is_list(self) -> bool {
        matches!(self, Self::List)
    }
}

/// Where a client holds a file an operation answers with, as the contract
/// chooses.
///
/// ```
/// use lunarlight_contract::{Form, Held, Operation};
///
/// let export = Operation::get("export note", "/notes/{id}/export").answers_file(200, Held::Memory);
/// assert_eq!(export.successes()[0].form(), Form::File(Held::Memory));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// In memory: the client answers its bytes, with its name and its
    /// content type.
    Memory,
    /// Unread: the client hands the stream over, as it hands a stream of
    /// events, with its name and its content type.
    Stream,
}

/// What an operation answers with on one status of success: a body of a
/// type or a list of it, in its form, or nothing.
///
/// ```
/// use lunarlight_contract::{Operation, Typed};
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#;
/// }
///
/// let list = Operation::get("list notes", "/notes").answers_list::<Note>(200);
/// let success = &list.successes()[0];
/// assert_eq!((success.answer(), success.is_list()), (Some("Note"), true));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Success {
    pub(crate) status: u16,
    pub(crate) answer: Option<String>,
    pub(crate) form: Form,
    /// Whether its body is a list, each item of its type, and not one
    /// value of it.
    pub(crate) listed: bool,
    /// The content type of the file it answers with, where it answers
    /// with a file of one: none where the file is of any.
    pub(crate) media: Option<String>,
}

impl Success {
    /// Its status.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// The name of the type it answers with, where it answers with a body
    /// of a type: the type of each item, where it
    /// [`is_list`](Self::is_list).
    #[must_use]
    pub fn answer(&self) -> Option<&str> {
        self.answer.as_deref()
    }

    /// How it answers with its body: [`Form::Json`] where it answers with
    /// none.
    #[must_use]
    pub const fn form(&self) -> Form {
        self.form
    }

    /// Whether it answers with a list, each item of its type, and not
    /// with one value of it.
    #[must_use]
    pub const fn is_list(&self) -> bool {
        self.listed
    }

    /// The content type of the file it answers with, in lower case, where
    /// it answers with a file of one: `image/png`. A file of any content
    /// type has none, and so does an answer that is no file.
    #[must_use]
    pub fn content_type(&self) -> Option<&str> {
        self.media.as_deref()
    }

    /// One on `status` of a file a client holds as `held` says, of the
    /// content type `written` in lower case, or of any where it names the
    /// bytes of anything or every type.
    pub(crate) fn file(status: u16, held: Held, written: &str) -> Self {
        let media = written.to_ascii_lowercase();
        Self {
            media: Some(media).filter(|media| !ANY.contains(&media.as_str())),
            ..Self::new(status, None, Form::File(held))
        }
    }

    /// One on `status`, of one value of `answer` in `form`, or of nothing
    /// where `answer` is none.
    pub(crate) const fn new(status: u16, answer: Option<String>, form: Form) -> Self {
        Self {
            status,
            answer,
            form,
            listed: false,
            media: None,
        }
    }

    /// Whether it answers with a body: one of a type, or a file.
    pub(crate) const fn carries(&self) -> bool {
        self.answer.is_some() || matches!(self.form, Form::File(_))
    }
}

/// A problem an operation may answer with, by its code, which each client
/// tells apart from any other: a refusal a caller may meet and act on,
/// such as a note that is shipped already.
///
/// ```
/// use lunarlight_contract::{Contract, Operation};
///
/// let forget = Operation::delete("forget note", "/notes/{id}").refuses("NOTE_SHIPPED", 409);
/// let contract = Contract::new().with(forget)?;
/// let refusal = &contract.operations()[0].refusals()[0];
/// assert_eq!((refusal.code(), refusal.status()), ("NOTE_SHIPPED", 409));
/// # Ok::<(), lunarlight_contract::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub(crate) code: String,
    pub(crate) status: u16,
}

impl Refusal {
    /// Its code, as the problem's `code` member says it.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The status it is answered with.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }
}

/// One route of the contract, as a client calls it: a name, a method and
/// a path template, the parameters of its query, the type of its body, and
/// what it answers on each status of success.
///
/// A body and an answer are each an object or one of a few, or a list of
/// them, which [`body_list`](Self::body_list) and
/// [`answers_list`](Self::answers_list) say: the type named is each
/// item's.
///
/// It is built in one expression and checked as a whole where it is
/// added, by [`Contract::with`](crate::Contract::with), or as a framework
/// holds it to a route of its application. Its answer is
/// `204` and nothing until [`answers`](Self::answers) or
/// [`answers_nothing`](Self::answers_nothing) says otherwise, and each of
/// them adds a status it succeeds with, so an operation that runs a job may
/// answer `200` with what it made and `202` with the job that makes it. Each
/// error is answered as an RFC 9457 problem, as Moth answers every one;
/// those a caller acts on are named by their code with
/// [`refuses`](Self::refuses), which each client tells apart.
///
/// ```
/// use lunarlight_contract::{Method, Operation, Typed};
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#;
/// }
///
/// let operation = Operation::get("show note", "/notes/{id}")
///     .doc("The note of this id.")
///     .query("version", false)
///     .query_repeated("tag", false)
///     .answers::<Note>(200)
///     .answers_nothing(202);
/// assert!(operation.queries()[1].repeated());
/// assert_eq!(operation.method(), Method::Get);
/// let successes: Vec<(u16, Option<&str>)> = operation
///     .successes()
///     .iter()
///     .map(|success| (success.status(), success.answer()))
///     .collect();
/// assert_eq!(successes, [(200, Some("Note")), (202, None)]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub(crate) name: String,
    pub(crate) method: Method,
    pub(crate) template: String,
    pub(crate) doc: Option<String>,
    pub(crate) query: Vec<Query>,
    pub(crate) body: Option<String>,
    /// Whether its body is one value of the type `body` names, or a
    /// list, each item of it.
    pub(crate) body_carried: Carried,
    /// What it answers with on each status of success, in the order of
    /// their statuses, never empty.
    pub(crate) successes: Vec<Success>,
    /// Whether its successes are the `204` of nothing it has until it is
    /// told one, which the first it is told takes the place of.
    pub(crate) untold: bool,
    /// What it answers with where it declines a request with an answer of a
    /// type, in the order of their statuses.
    pub(crate) declined: Vec<Declined>,
    /// Each problem it names, in the order of their statuses, and of their
    /// naming within one.
    pub(crate) refusals: Vec<Refusal>,
    /// Whether it is sent without the contract's credential.
    pub(crate) public: bool,
    /// Whether a body that is off its type is answered with each place
    /// it is off.
    pub(crate) checked: bool,
    /// The kind of each rule its body is held to beside its type, each
    /// once, in the order they run.
    pub(crate) rules: Vec<String>,
    /// Since when it is deprecated and when it goes, where it is going.
    pub(crate) retirement: Option<Retirement>,
    /// Whether each request names an `Idempotency-Key`, where it is asked
    /// with one.
    pub(crate) keyed: Option<Keyed>,
    pub(crate) types: Types,
    /// Its template as `lunarlight-http` reads it, which a contract reads
    /// as it takes the operation.
    pub(crate) path: Option<PathTemplate>,
}

impl Operation {
    /// The operation `name` of `method` on `template`, a path template as
    /// `lunarlight-http` reads one, the route's own. Its name is words,
    /// which each client cases as its language names a function: `show
    /// note`, `show_note` and `showNote` are one name.
    #[must_use]
    pub fn new(method: Method, name: &str, template: &str) -> Self {
        Self {
            name: name.to_owned(),
            method,
            template: template.to_owned(),
            doc: None,
            query: Vec::new(),
            body: None,
            body_carried: Carried::One,
            successes: vec![Success::new(204, None, Form::Json)],
            untold: true,
            declined: Vec::new(),
            refusals: Vec::new(),
            public: false,
            checked: false,
            rules: Vec::new(),
            retirement: None,
            keyed: None,
            types: Types::default(),
            path: None,
        }
    }

    /// A `GET` of `template`.
    #[must_use]
    pub fn get(name: &str, template: &str) -> Self {
        Self::new(Method::Get, name, template)
    }

    /// A `POST` to `template`.
    #[must_use]
    pub fn post(name: &str, template: &str) -> Self {
        Self::new(Method::Post, name, template)
    }

    /// A `PUT` of `template`.
    #[must_use]
    pub fn put(name: &str, template: &str) -> Self {
        Self::new(Method::Put, name, template)
    }

    /// A `PATCH` of `template`.
    #[must_use]
    pub fn patch(name: &str, template: &str) -> Self {
        Self::new(Method::Patch, name, template)
    }

    /// A `DELETE` of `template`.
    #[must_use]
    pub fn delete(name: &str, template: &str) -> Self {
        Self::new(Method::Delete, name, template)
    }

    /// The operation, with `text` as what it does: the doc of each
    /// client's function, as plain text, and its description in `OpenAPI`.
    #[must_use]
    pub fn doc(self, text: &str) -> Self {
        Self {
            doc: Some(text.to_owned()),
            ..self
        }
    }

    /// The operation, its body held to its type before the handler reads
    /// it, as a server does that holds each body to its type's schema:
    /// a body that is off its type is answered `422` with a problem that
    /// names each place it is off, which the contract describes and each
    /// client reads. It says nothing of an operation that reads no body.
    #[must_use]
    pub fn checked(self) -> Self {
        Self {
            checked: true,
            ..self
        }
    }

    /// Whether a body that is off its type is answered `422` with each
    /// place it is off, as [`Operation::checked`] says.
    #[must_use]
    pub const fn is_checked(&self) -> bool {
        self.checked
    }

    /// The operation, reading a JSON body of the type `rules` hold that is
    /// [`checked`](Self::checked) and then held to `rules`, as a route does
    /// whose handler stands behind them. The contract names the kind of
    /// each rule as a reason a place may have, beside the keywords of a
    /// schema, for a client to match on.
    ///
    /// ```
    /// use lunarlight_contract::{Contract, Operation, Ruling, Typed};
    ///
    /// struct Stay;
    ///
    /// impl Typed for Stay {
    ///     const NAME: &str = "Stay";
    ///     const SCHEMA: &str = r#"{"type": "object", "properties": {"nights": {"type": "integer"}}, "required": ["nights"]}"#;
    /// }
    ///
    /// struct StayRules;
    ///
    /// impl Ruling for StayRules {
    ///     type Body = Stay;
    ///
    ///     fn kinds(&self) -> impl Iterator<Item = &'static str> {
    ///         ["no_night", "no_night"].into_iter()
    ///     }
    /// }
    ///
    /// let contract = Contract::new().with(Operation::post("book", "/stays").ruled(&StayRules))?;
    /// let book = &contract.operations()[0];
    /// assert_eq!((book.body_type(), book.is_checked()), (Some("Stay"), true));
    /// assert_eq!(book.rules(), ["no_night"]);
    /// # Ok::<(), lunarlight_contract::Error>(())
    /// ```
    #[must_use]
    pub fn ruled<R: Ruling>(self, rules: &R) -> Self {
        let mut named: Vec<String> = Vec::new();
        for kind in rules.kinds() {
            if !named.iter().any(|held| held == kind) {
                named.push(kind.to_owned());
            }
        }
        Self {
            rules: named,
            ..self.body::<R::Body>().checked()
        }
    }

    /// The kind of each rule its body is held to beside its type, in the
    /// order they run, as [`Operation::ruled`] says.
    #[must_use]
    pub fn rules(&self) -> &[String] {
        &self.rules
    }

    /// The operation, answering `status` with a problem of `code` where
    /// it refuses a request as `code` says, in place of any refusal of that
    /// code it named: one each client tells apart by its code from any
    /// other error. A problem named on `422` shares that answer with the
    /// places of a body that is [`checked`](Self::checked).
    #[must_use]
    pub fn refuses(mut self, code: &str, status: u16) -> Self {
        self.refusals.retain(|named| named.code != code);
        let at = self
            .refusals
            .partition_point(|named| named.status <= status);
        let code = code.to_owned();
        self.refusals.insert(at, Refusal { code, status });
        self
    }

    /// The operation, refusing a request with a problem of `code` on
    /// `status` beside each it names, as [`refuses`](Self::refuses) does:
    /// one a server answers before the route's own work, which it adds to
    /// an operation described of its own.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Conflict`] where it names `code` on
    /// another status.
    pub fn refusing(self, code: &str, status: u16) -> Result<Self, Error> {
        let mut own = self.refusals.iter();
        if own.any(|named| named.code == code && named.status != status) {
            return Err(Error::new(Kind::Conflict, code));
        }
        Ok(self.refuses(code, status))
    }

    /// The operation, refusing a request with a problem of `code`, on the
    /// status the code is declared with, as [`refuses`](Self::refuses)
    /// does.
    #[cfg(feature = "problem")]
    #[must_use]
    pub fn refuses_with(self, code: lunarlight_problem::Code) -> Self {
        let declared = code.declaration();
        self.refuses(declared.code, declared.status)
    }

    /// The operation, sent without the credential of the contract's
    /// [`Carrier`](crate::Carrier): one a caller makes before it has
    /// one, as it signs in. An operation is sent with it otherwise.
    #[must_use]
    pub fn public(self) -> Self {
        Self {
            public: true,
            ..self
        }
    }

    /// The operation, going as `retirement` says: deprecated since a day,
    /// taken out on another where that is decided, and what follows it. The
    /// document names it `deprecated`, and a contract without it breaks its
    /// clients until its day.
    ///
    /// An application's own operation is told so by its route where its
    /// framework says it, as `lunarlight-moth-contract` does when it is
    /// described; this is for a contract built with no application.
    #[must_use]
    pub fn retired(self, retirement: Retirement) -> Self {
        Self {
            retirement: Some(retirement),
            ..self
        }
    }

    /// Since when it is deprecated, when it goes and what follows it, where
    /// it is going.
    #[must_use]
    pub const fn retirement(&self) -> Option<&Retirement> {
        self.retirement.as_ref()
    }

    /// The operation, asked with an `Idempotency-Key` as `keyed` says and
    /// carried out once for each. The document names the header, and the
    /// kind of each problem a request is refused with for its key.
    ///
    /// An application's own operation is told so by its route where its
    /// framework says it, as `lunarlight-moth-contract` does when it is
    /// described; this is for a contract built with no application.
    #[must_use]
    pub fn keyed(self, keyed: Keyed) -> Self {
        Self {
            keyed: Some(keyed),
            ..self
        }
    }

    /// Whether each request names an `Idempotency-Key`, where it is asked
    /// with one.
    #[must_use]
    pub const fn asks_a_key(&self) -> Option<Keyed> {
        self.keyed
    }

    /// The operation, reading the text `name` of the query, which a
    /// request gives always where it is `required`, and may leave out
    /// otherwise.
    #[must_use]
    pub fn query(mut self, name: &str, required: bool) -> Self {
        self.query.push(Query {
            name: name.to_owned(),
            required,
            repeated: false,
        });
        self
    }

    /// The operation, reading the texts `name` of the query, each written
    /// as a pair of its own, `?tag=a&tag=b`, which a request gives once at
    /// least where they are `required`, and may leave out otherwise.
    #[must_use]
    pub fn query_repeated(mut self, name: &str, required: bool) -> Self {
        self.query.push(Query {
            name: name.to_owned(),
            required,
            repeated: true,
        });
        self
    }

    /// The operation, reading a JSON body of `T`, which every request
    /// sends.
    #[must_use]
    pub fn body<T: Typed + ?Sized>(self) -> Self {
        self.body_with(&Described::of::<T>())
    }

    /// The operation, reading a JSON body of `described`, whose schema is
    /// made when the program runs, which every request sends.
    #[must_use]
    pub fn body_with(mut self, described: &Described) -> Self {
        self.types.extend(described.types());
        self.body = Some(described.name().to_owned());
        self.body_carried = Carried::One;
        self
    }

    /// The operation, reading a JSON body that is a list, each item of
    /// `T`, which every request sends, empty where it has none.
    #[must_use]
    pub fn body_list<T: Typed + ?Sized>(self) -> Self {
        self.body_list_with(&Described::of::<T>())
    }

    /// The operation, reading a JSON body that is a list, each item of
    /// `described`, whose schema is made when the program runs, as
    /// [`body_list`](Self::body_list) does.
    #[must_use]
    pub fn body_list_with(mut self, described: &Described) -> Self {
        self.types.extend(described.types());
        self.body = Some(described.name().to_owned());
        self.body_carried = Carried::List;
        self
    }

    /// The operation, answering `status` with a JSON body of `T`, beside
    /// the other statuses it answers with, and in place of what it answered
    /// with on `status`.
    #[must_use]
    pub fn answers<T: Typed + ?Sized>(self, status: u16) -> Self {
        self.answers_with(status, &Described::of::<T>())
    }

    /// The operation, answering `status` with a JSON body of `described`,
    /// whose schema is made when the program runs, as
    /// [`answers`](Self::answers) does.
    #[must_use]
    pub fn answers_with(mut self, status: u16, described: &Described) -> Self {
        self.types.extend(described.types());
        let answer = Some(described.name().to_owned());
        self.succeeding(Success::new(status, answer, Form::Json))
    }

    /// The operation, answering `status` with a JSON body that is a list,
    /// each item of `T`, as [`answers`](Self::answers) does.
    #[must_use]
    pub fn answers_list<T: Typed + ?Sized>(self, status: u16) -> Self {
        self.answers_list_with(status, &Described::of::<T>())
    }

    /// The operation, answering `status` with a JSON body that is a list,
    /// each item of `described`, whose schema is made when the program
    /// runs, as [`answers`](Self::answers) does.
    #[must_use]
    pub fn answers_list_with(mut self, status: u16, described: &Described) -> Self {
        self.types.extend(described.types());
        let answer = Some(described.name().to_owned());
        self.succeeding(Success {
            listed: true,
            ..Success::new(status, answer, Form::Json)
        })
    }

    /// The operation, answering `status` with nothing, as
    /// [`answers`](Self::answers) does.
    #[must_use]
    pub fn answers_nothing(self, status: u16) -> Self {
        self.succeeding(Success::new(status, None, Form::Json))
    }

    /// The operation, answering `status` with a stream of server-sent
    /// events, each one's data JSON of `T`. A stream is its operation's one
    /// success: it takes the place of every other, and one told after it
    /// takes its place, as a file's does.
    #[must_use]
    pub fn streams<T: Typed + ?Sized>(self, status: u16) -> Self {
        self.streams_with(status, &Described::of::<T>())
    }

    /// The operation, answering `status` with a stream of server-sent
    /// events, each one's data JSON of `described`, whose schema is made
    /// when the program runs, as [`streams`](Self::streams) does.
    #[must_use]
    pub fn streams_with(mut self, status: u16, described: &Described) -> Self {
        self.types.extend(described.types());
        let answer = Some(described.name().to_owned());
        self.succeeding(Success::new(status, answer, Form::Events))
    }

    /// The operation, answering `status` with a file of any content type,
    /// which each client holds as `held` says. A file is its operation's
    /// one success, as a stream of events is.
    #[must_use]
    pub fn answers_file(self, status: u16, held: Held) -> Self {
        self.succeeding(Success::new(status, None, Form::File(held)))
    }

    /// The operation, answering `status` with a file of `content_type`,
    /// such as `image/png`, which each client asks for and holds as `held`
    /// says, as [`answers_file`](Self::answers_file) does. A content type
    /// is written in any case and held in lower case, and
    /// `application/octet-stream`, the bytes of anything, or `*/*` is a
    /// file of any content type.
    ///
    /// ```
    /// use lunarlight_contract::{Held, Operation};
    ///
    /// let picture = Operation::get("show picture", "/notes/{id}/picture")
    ///     .answers_file_of(200, Held::Memory, "image/PNG");
    /// assert_eq!(picture.successes()[0].content_type(), Some("image/png"));
    /// ```
    #[must_use]
    pub fn answers_file_of(self, status: u16, held: Held, content_type: &str) -> Self {
        self.succeeding(Success::file(status, held, content_type))
    }

    /// The operation, succeeding as `success` says, beside the other
    /// statuses it was told and in place of the one it had untold; a
    /// stream of events or a file alone.
    pub(crate) fn succeeding(mut self, success: Success) -> Self {
        let alone = |success: &Success| success.form != Form::Json;
        if self.untold || success.form != Form::Json || self.successes.iter().any(alone) {
            self.successes.clear();
            self.untold = false;
        }
        let status = success.status;
        match self
            .successes
            .binary_search_by_key(&status, |success| success.status)
        {
            Ok(at) => {
                if let Some(told) = self.successes.get_mut(at) {
                    *told = success;
                }
            }
            Err(at) => self.successes.insert(at, success),
        }
        self
    }

    /// Its name, as it was given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its method.
    #[must_use]
    pub const fn method(&self) -> Method {
        self.method
    }

    /// Its path template, as it was given.
    #[must_use]
    pub fn template(&self) -> &str {
        &self.template
    }

    /// What it does, where it says.
    #[must_use]
    pub fn what(&self) -> Option<&str> {
        self.doc.as_deref()
    }

    /// The parameters of its query, in the order they were given.
    #[must_use]
    pub fn queries(&self) -> &[Query] {
        &self.query
    }

    /// The name of the type of its body, where it reads one: the type of
    /// each item, where its [`body_is_list`](Self::body_is_list).
    #[must_use]
    pub fn body_type(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// Whether its body is a list, each item of its type, and not one
    /// value of it.
    #[must_use]
    pub const fn body_is_list(&self) -> bool {
        self.body_carried.is_list()
    }

    /// What it answers with on each status of success, in the order of
    /// their statuses: one at least.
    #[must_use]
    pub fn successes(&self) -> &[Success] {
        &self.successes
    }

    /// Each problem it names, in the order of their statuses, and of their
    /// naming within one.
    #[must_use]
    pub fn refusals(&self) -> &[Refusal] {
        &self.refusals
    }

    /// Whether it is sent without the contract's credential.
    #[must_use]
    pub const fn is_public(&self) -> bool {
        self.public
    }

    /// The name of each type it answers with, in the order of their
    /// statuses, a success's before one it declines with.
    pub(crate) fn answers_named(&self) -> impl Iterator<Item = &String> {
        self.successes
            .iter()
            .filter_map(|success| success.answer.as_ref())
            .chain(self.declined.iter().map(|declined| &declined.answer))
    }

    /// Its route, whatever its parameters are named: its template's
    /// [`shape`], once a contract has read it, and its text before.
    pub(crate) fn route(&self) -> String {
        self.path
            .as_ref()
            .map_or_else(|| self.template.clone(), shape)
    }
}

/// `name` as its words, each in lower case, joined with nothing: what
/// tells two names apart in every client. Snake case would part `list v2`
/// from `list v 2`, which camel case writes alike as `listV2`, and PHP
/// reads a method's name in any case, so two names whose words fold to one
/// text are one name.
pub(crate) fn folded(name: &str) -> String {
    words(name)
        .iter()
        .map(|word| word.to_ascii_lowercase())
        .collect()
}

/// A piece of a path template: text, or a parameter by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece<'t> {
    Text(&'t str),
    Parameter(&'t str),
}

/// `template` in pieces: the text between its parameters, and each
/// parameter, in their order. A template holds no brace outside its
/// parameters, so each parameter is where `{name}` is written next, and
/// it starts with `/` and parts two parameters with text, so no piece of
/// text but the last can be empty.
pub(crate) fn pieces(template: &PathTemplate) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = template.as_str();
    for name in template.parameters() {
        let written = format!("{{{name}}}");
        let (text, after) = rest.split_once(written.as_str()).unwrap_or_default();
        pieces.push(Piece::Text(text));
        pieces.push(Piece::Parameter(name));
        rest = after;
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest));
    }
    pieces
}

/// `template` with each parameter's name left out, `/notes/{}`: two
/// templates that are one route whatever their parameters are named.
pub(crate) fn shape(template: &PathTemplate) -> String {
    pieces(template)
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(text) => text,
            Piece::Parameter(_) => "{}",
        })
        .collect()
}

#[cfg(test)]
mod tests;
