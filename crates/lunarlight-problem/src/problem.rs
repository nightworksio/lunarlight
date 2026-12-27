//! One shape for everything that goes wrong.

use std::fmt;
use std::time::Duration;

use lunarlight_said::{Said, Says, Sentence};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::code::{Code, Severity};
use crate::member::{MemberError, Members};
use crate::sentences::Sentences;
use crate::withheld::Quoted;

/// Something that went wrong, in the form its reader can act on.
///
/// What happened, what it means and what to do are required rather than a
/// convention, so a problem that explains nothing cannot be constructed. An
/// error without a remedy is a dead end, and "the remedy comes later" is how
/// an error model erodes, one message at a time. The wording is here because
/// every surface must say the same thing; colour, wrapping and placement are
/// the surface's business.
///
/// It serialises as a problem document (RFC 9457), to be answered with the
/// status [`status`](Self::status) gives as `application/problem+json`:
///
/// | Member | Holds |
/// |--------|-------|
/// | `type` | the code's place in the error index |
/// | `title` | the code's title, the same every time |
/// | `status` | the code's status |
/// | `detail` | what happened |
/// | `code`, `means`, `todo` | the rest of the explanation |
/// | `severity` | the code's severity |
/// | `retry_after` | whole seconds until asking again may succeed, where it is known |
/// | `message` | what `detail`, `means` and `todo` say in no language, each an id and its public arguments, where they are messages |
/// | `cause` | the problem that led to this one, as a document of its own, where there is one |
/// | each extension member | the JSON it was given with, after the others, in the order they were given |
///
/// The technical [`detail`](Self::detail) is not in the document. It is for
/// whoever runs the service, in a log or on a terminal, and a document is
/// read by whoever called it.
///
/// Its [`Debug`] shows an extension member by its name alone. A member's
/// value is whatever the caller wrote into it, and leaves in the document
/// and through [`members`](Self::members), which are asked for by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    code: Code,
    // The sentences never grow once written, so each is held in no more
    // room than it takes, which keeps a problem small enough to be the
    // error of a `Result` that is handed back as cheaply as its value.
    what: Box<str>,
    means: Box<str>,
    todo: Box<str>,
    detail: Option<Quoted>,
    retry_after: Option<Duration>,
    cause: Option<Box<Problem>>,
    // Most problems have neither, so those that have none pay a pointer.
    beside: Option<Box<Beside>>,
}

/// What a problem holds beside its explanation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Beside {
    /// Its extension members.
    members: Members,
    /// What its sentences say in no language, where they are messages.
    said: Option<Sentences>,
    /// What its technical detail says in no language, where it is a
    /// message.
    detail: Option<Said<'static>>,
}

impl Problem {
    /// The problem `code`: `what` happened, in one plain sentence, what it
    /// `means` for the reader, and `todo`, phrased as something to do rather
    /// than something to know.
    #[must_use]
    pub fn new(
        code: Code,
        what: impl Into<String>,
        means: impl Into<String>,
        todo: impl Into<String>,
    ) -> Self {
        Self {
            code,
            what: String::into_boxed_str(what.into()),
            means: String::into_boxed_str(means.into()),
            todo: String::into_boxed_str(todo.into()),
            detail: None,
            retry_after: None,
            cause: None,
            beside: None,
        }
    }

    /// The problem `code` whose three texts are sentences: what
    /// happened, what it means and what to do, each in English as
    /// [`new`](Self::new) takes it, with its id and its arguments kept
    /// beside it. The document holds those in its member `message`, for
    /// whoever shows it in another language.
    ///
    /// The document writes the English whole, so each is a [`Sentence`],
    /// which has no private argument. A path, or a text a stranger sent,
    /// belongs in the [detail](Self::detailed), which no document holds, and
    /// a message that has one does not compile here:
    ///
    /// ```compile_fail
    /// use lunarlight_said::{Message, Sentence};
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 409, title: "Shipped", docs: "Return it instead." }
    /// }
    ///
    /// let (path, plain) = ("/run/order", Sentence::plain("acme.plain", "Return it."));
    /// let what = Message::new("acme.what", format!("{path} is gone.")).private("path", path);
    /// let problem = lunarlight_problem::Problem::saying(ACME_E0001, &what, &plain, &plain);
    /// ```
    ///
    /// ```
    /// use lunarlight_said::Sentence;
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 409, title: "Shipped", docs: "Return it instead." }
    /// }
    ///
    /// let what = Sentence::new("acme.shipped.what", "Order 7 shipped.".to_owned()).public("order", "7");
    /// let means = Sentence::plain("acme.shipped.means", "It cannot be changed.");
    /// let todo = Sentence::plain("acme.shipped.todo", "Return it.");
    /// let problem = lunarlight_problem::Problem::saying(ACME_E0001, &what, &means, &todo);
    /// assert_eq!(problem.what(), "Order 7 shipped.");
    /// assert!(problem.document().ends_with(
    ///     r#""message":{"detail":{"id":"acme.shipped.what","arguments":{"order":"7"}},"means":{"id":"acme.shipped.means","arguments":{}},"todo":{"id":"acme.shipped.todo","arguments":{}}}}"#
    /// ));
    /// ```
    #[must_use]
    pub fn saying(
        code: Code,
        what: &Sentence<'_>,
        means: &Sentence<'_>,
        todo: &Sentence<'_>,
    ) -> Self {
        let beside = Beside {
            members: Members::default(),
            said: Some(Sentences::of(what, means, todo)),
            detail: None,
        };
        Self {
            beside: Some(Box::new(beside)),
            ..Self::new(code, what.to_string(), means.to_string(), todo.to_string())
        }
    }

    /// The problem with the underlying technical detail, any credential in it
    /// withheld.
    ///
    /// Detail is where a service's own words are quoted, and a service that
    /// echoes its configuration back in an error message is an ordinary thing
    /// rather than an exotic one. So the withholding happens here rather than
    /// at each place that quotes one: a rule to remember at every one of them
    /// is a rule that holds until somebody is in a hurry.
    #[must_use]
    pub fn with_detail(mut self, detail: &str) -> Self {
        self.detail = Some(Quoted::new(detail));
        if let Some(beside) = &mut self.beside {
            beside.detail = None;
        }
        self
    }

    /// The problem with `detail`, a message, as its technical detail: its
    /// English as [`with_detail`](Self::with_detail) takes one, any
    /// credential in it withheld, and what it says in no language kept
    /// beside it, for a log or a terminal in another language.
    #[must_use]
    pub fn detailed(self, detail: &impl Says) -> Self {
        let mut detailed = self.with_detail(&detail.to_string());
        let beside = detailed.beside.get_or_insert_default();
        beside.detail = Some(detail.said().into_owned());
        detailed
    }

    /// The problem `code` an error is: what happened, what it means and
    /// what to do, as [`new`](Self::new) takes them, and the error's own
    /// sentence as its [detail](Self::with_detail), withheld as every
    /// detail is. It is how an error explains itself, its sentence kept for
    /// the log beside the words a reader acts on.
    #[must_use]
    pub fn of(code: Code, [what, means, todo]: [&str; 3], error: &impl fmt::Display) -> Self {
        Self::new(code, what, means, todo).with_detail(&error.to_string())
    }

    /// The problem, saying that asking again may succeed once `wait` has
    /// passed, and not before.
    ///
    /// A value the problem carries and nothing more: whoever answers with it
    /// says it as a `Retry-After` header, and whoever tries again decides
    /// whether to. A wait is said in whole seconds, as that header says it, so
    /// a part of a second is rounded up: asking a moment late costs a moment,
    /// and asking a moment early costs another refusal.
    #[must_use]
    pub fn with_retry_after(mut self, wait: Duration) -> Self {
        let rounded = if wait.subsec_nanos() == 0 {
            wait.as_secs()
        } else {
            wait.as_secs().saturating_add(1)
        };
        self.retry_after = Some(Duration::from_secs(rounded));
        self
    }

    /// The problem, led to by `cause`.
    ///
    /// Several problems often share one root: twenty requests fail because
    /// one name does not resolve. Each says what happened to it, and the
    /// cause says why, once, where every one of them can point at it.
    #[must_use]
    pub fn caused_by(mut self, cause: Self) -> Self {
        self.cause = Some(Box::new(cause));
        self
    }

    /// The problem, its document holding the member `name` of `value`
    /// beside its own: an extension member, as RFC 9457 names one, which
    /// says of this one problem what its code does not, such as each
    /// field of a form that was refused.
    ///
    /// `value` is one JSON value, as text, and is written into the
    /// document as it is given, without the whitespace around it, after
    /// the document's own members and the extension members given before.
    /// It is the caller's to build, and nothing is withheld from it: it is
    /// for whoever is answered with the document, and is in no log line,
    /// as [`Display`](fmt::Display) writes none and [`Debug`] the name
    /// alone.
    ///
    /// # Errors
    ///
    /// [`MemberError`] where the name is none every language writes, is
    /// one the document writes itself or one given before, where the
    /// problem holds [`MOST_MEMBERS`](crate::MOST_MEMBERS) already, and
    /// where the value is longer than
    /// [`MOST_MEMBER_BYTES`](crate::MOST_MEMBER_BYTES), nests deeper than
    /// [`MOST_MEMBER_DEPTH`](crate::MOST_MEMBER_DEPTH) or is not JSON.
    pub fn with_member(mut self, name: &str, value: &str) -> Result<Self, MemberError> {
        let held = self.beside.take().map(|held| *held).unwrap_or_default();
        self.beside = Some(Box::new(Beside {
            members: held.members.with(name, value)?,
            ..held
        }));
        Ok(self)
    }

    /// Its extension members, each its name and the JSON text of its
    /// value, in the order they were given.
    pub fn members(&self) -> impl Iterator<Item = (&str, &str)> {
        self.beside.iter().flat_map(|held| held.members.each())
    }

    /// What its three sentences say in no language, where it was made of
    /// them, by [`saying`](Self::saying).
    #[must_use]
    pub fn said(&self) -> Option<&Sentences> {
        self.beside.as_ref()?.said.as_ref()
    }

    /// The problem with its three sentences in other words, as `say` puts
    /// each into the language of whoever reads the document, or nothing
    /// where it was not made of messages or `say` has none for one of them:
    /// a problem is told in one language.
    ///
    /// All else is as it was, what the sentences say in no language and the
    /// detail with it, so the log of a problem is written from the one this
    /// was made of. A cause is in other words where all three of its own
    /// are.
    ///
    /// ```
    /// use lunarlight_said::Sentence;
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 409, title: "Shipped", docs: "Return it instead." }
    /// }
    ///
    /// let what = Sentence::plain("acme.shipped", "The order was sent.");
    /// let problem = lunarlight_problem::Problem::saying(ACME_E0001, &what, &what, &what);
    /// let dutch = problem.translated(&|said| {
    ///     (said.id() == "acme.shipped").then(|| "De bestelling is verstuurd.".to_owned())
    /// });
    /// assert_eq!(dutch.map(|dutch| dutch.what().to_owned()).as_deref(), Some("De bestelling is verstuurd."));
    /// assert_eq!(problem.translated(&|_| None), None);
    /// ```
    #[must_use]
    pub fn translated(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Option<Self> {
        let said = self.said()?;
        let [what, means, todo] = [said.what(), said.means(), said.todo()].map(say);
        let mut translated = self.clone();
        translated.what = what?.into_boxed_str();
        translated.means = means?.into_boxed_str();
        translated.todo = todo?.into_boxed_str();
        if let Some(cause) = &mut translated.cause
            && let Some(other) = cause.translated(say)
        {
            **cause = other;
        }
        Some(translated)
    }

    /// What its technical detail says in no language, where it is a message,
    /// given by [`detailed`](Self::detailed). As the detail itself, it is
    /// in no document.
    #[must_use]
    pub fn detail_said(&self) -> Option<&Said<'static>> {
        self.beside.as_ref()?.detail.as_ref()
    }

    /// The kind of problem it is.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// The kind of the error: its code, as [`Code::as_str`] says it, which
    /// is the same in every language and names the problem in its index.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.code.as_str()
    }

    /// What happened.
    #[must_use]
    pub fn what(&self) -> &str {
        &self.what
    }

    /// What it means for the reader.
    #[must_use]
    pub fn means(&self) -> &str {
        &self.means
    }

    /// What to do about it.
    #[must_use]
    pub fn todo(&self) -> &str {
        &self.todo
    }

    /// The underlying technical detail, available but never leading.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_ref().map(Quoted::as_str)
    }

    /// How long until asking again may succeed, in whole seconds, where it is
    /// known.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.retry_after
    }

    /// The problem that led to this one, where there is one.
    #[must_use]
    pub fn cause(&self) -> Option<&Self> {
        self.cause.as_deref()
    }

    /// The HTTP status a surface answering requests says it with: the one its
    /// code is declared with.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.code.declaration().status
    }

    /// How much it matters: as much as its code is declared to.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.code.declaration().severity
    }

    /// What a process that ends on it exits with: the number its code is
    /// declared with.
    #[must_use]
    pub const fn exit(&self) -> u8 {
        self.code.declaration().exit
    }

    /// Its problem document (RFC 9457), as the text a surface answers a
    /// request with, under its [`status`](Self::status) and
    /// `application/problem+json`: the members its serialisation writes,
    /// in their order, its cause a document of its own, and the detail
    /// given with [`with_detail`](Self::with_detail) left out; `what` is
    /// the document's `detail`.
    ///
    /// Every surface that answers with one writes it here, so no two write
    /// a member, an escape or the order of the members differently.
    ///
    /// ```
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 409, title: "Shipped", docs: "Return it instead." }
    /// }
    ///
    /// let problem = lunarlight_problem::Problem::new(ACME_E0001, "Order 7 shipped.", "m", "t");
    /// assert_eq!(
    ///     problem.document(),
    ///     r#"{"type":"https://acme.example/errors#acme_e0001","title":"Shipped","status":409,"detail":"Order 7 shipped.","code":"ACME_E0001","means":"m","todo":"t","severity":"error"}"#
    /// );
    /// ```
    #[must_use]
    pub fn document(&self) -> String {
        // Every member is text or a number, which JSON writes whatever it
        // holds, so the writing cannot fail; were it to, an empty text is
        // no document, and refused by whatever reads one.
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The code and what happened, on one line, for a log. A surface with room
/// for it shows the rest too.
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.what)
    }
}

/// Its cause is its source, so whatever walks a chain of errors walks the
/// problems that led to this one.
impl std::error::Error for Problem {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause
            .as_deref()
            .map(|cause| cause as &(dyn std::error::Error + 'static))
    }
}

impl Serialize for Problem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let declared = self.code.declaration();
        // A map, as the names of its extension members are the caller's.
        let mut document = serializer.serialize_map(None)?;
        document.serialize_entry("type", declared.uri().as_str())?;
        document.serialize_entry("title", declared.title)?;
        document.serialize_entry("status", &declared.status)?;
        document.serialize_entry("detail", self.what())?;
        document.serialize_entry("code", declared.code)?;
        document.serialize_entry("means", self.means())?;
        document.serialize_entry("todo", self.todo())?;
        document.serialize_entry("severity", declared.severity.as_str())?;
        // Only where there is something to say: a member that is there with
        // nothing in it reads as a wait of no time, or a cause that is empty.
        if let Some(wait) = self.retry_after {
            document.serialize_entry("retry_after", &wait.as_secs())?;
        }
        if let Some(said) = self.said() {
            document.serialize_entry("message", said)?;
        }
        if let Some(cause) = self.cause() {
            document.serialize_entry("cause", cause)?;
        }
        // Each is written as the JSON it was read as when it was given.
        for (name, value) in self.beside.iter().flat_map(|held| held.members.written()) {
            document.serialize_entry(name, value)?;
        }
        document.end()
    }
}

/// Turns a typed error into the problem its reader sees.
///
/// The code is the caller's, because a component's error arises in many
/// projects and each has its own codes. A caller that gives different failures
/// different codes asks the error which one it is first.
pub trait Explain {
    /// This error, explained, as the problem `code`.
    #[must_use]
    fn explain(&self, code: Code) -> Problem;
}

#[cfg(test)]
mod tests;
