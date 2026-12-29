//! One shape for everything that goes wrong.

use std::fmt;
use std::time::Duration;

use lunarlight_said::{Said, Says, Sentence};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::code::{Code, Severity};
use crate::member::{MemberError, Members};
use crate::remedy::{Remedy, quoted};
use crate::sentences::{Sentences, Titled};
use crate::state::State;
use crate::step::Step;
use crate::withheld::{self, Quoted, QuotedSaid};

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
/// | `title` | the code's title, the same every time but for the language |
/// | `status` | the code's status |
/// | `detail` | what happened |
/// | `code`, `means`, `todo` | the rest of the explanation |
/// | `severity` | the code's severity |
/// | `state` | where it [stands](State), where the reader cannot simply act on it |
/// | `retry_after` | whole seconds until asking again may succeed, where it is known |
/// | `remedies` | each [thing to do](Remedy), the most likely first and `todo` that one, where there are more or one names its place |
/// | `steps` | each [step](Step) of the work it ended part-way, with what it came to |
/// | `detail_withheld` | `true` where it has a detail and [says so](Self::marking_detail), of the outermost alone |
/// | `message` | what `detail`, `means` and `todo` say in no language, each an id and its public arguments, where they are messages, and `title` where its code names its id |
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
    detail: Option<QuotedSaid>,
    /// Where it stands.
    state: State,
    /// Where what to do is done.
    place: Option<Quoted>,
    /// What else there is to do.
    others: Vec<Remedy>,
    /// What each step came to.
    steps: Vec<Step>,
    /// Whether its document says that it has a detail.
    marking: bool,
    /// Its code's title in the language it is told in.
    title: Option<Box<str>>,
}

impl Problem {
    /// The problem `code`: `what` happened, in one plain sentence, what it
    /// `means` for the reader, and `todo`, phrased as something to do rather
    /// than something to know.
    ///
    /// Any credential in each is withheld, as a step's name is: `what` is
    /// the line [`Display`](fmt::Display) writes and the document's
    /// `detail`, and a caller may have made it of what another system said,
    /// as `format!("… {error}")` does.
    ///
    /// ```
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 502, title: "Not sent", docs: "Try again." }
    /// }
    ///
    /// let said = "the relay answered: Authorization: Bearer hunter2-hunter2";
    /// let problem = lunarlight_problem::Problem::new(ACME_E0001, said, "m", "t");
    /// assert!(!problem.what().contains("hunter2"));
    /// assert!(!problem.to_string().contains("hunter2"));
    /// ```
    #[must_use]
    pub fn new(
        code: Code,
        what: impl Into<String>,
        means: impl Into<String>,
        todo: impl Into<String>,
    ) -> Self {
        let [what, means, todo] =
            [what.into(), means.into(), todo.into()].map(|text| withheld::withheld_text(&text));
        Self::made(code, what, means, todo)
    }

    /// The problem `code` of three texts withheld already.
    fn made(code: Code, what: String, means: String, todo: String) -> Self {
        Self {
            code,
            what: what.into_boxed_str(),
            means: means.into_boxed_str(),
            todo: todo.into_boxed_str(),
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
    /// whoever shows it in another language. What reads as a credential in
    /// an argument is withheld from both.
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
        let ([what, means, todo], said) = Sentences::of([what, means, todo]);
        let beside = Beside {
            said: Some(said),
            ..Beside::default()
        };
        // `Sentences::of` withholds each English that has an argument; one
        // with none is the application's own words.
        Self {
            beside: Some(Box::new(beside)),
            ..Self::made(code, what, means, todo)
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
    ///
    /// An empty detail is none.
    #[must_use]
    pub fn with_detail(mut self, detail: &str) -> Self {
        self.detail = quoted(detail);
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
        let (english, said) = QuotedSaid::of(detail);
        self.with_detail(&english)
            .with(|beside| beside.detail = Some(said))
    }

    /// The problem, its document saying in `detail_withheld` that there is a
    /// detail which is not in it: for a caller who may ask whoever runs the
    /// service for the rest. A problem with no detail says nothing of one.
    ///
    /// Nothing says it unasked, as that there is more to know is itself
    /// something a stranger learns. A problem that led to this one is not
    /// marked in this one's document, whatever it says of itself.
    #[must_use]
    pub fn marking_detail(self) -> Self {
        self.with(|beside| beside.marking = true)
    }

    /// The problem, standing where `state` says.
    #[must_use]
    pub fn in_state(self, state: State) -> Self {
        self.with(|beside| beside.state = state)
    }

    /// The problem, naming where what to do is done, as [`Remedy::at`] names
    /// it of another remedy.
    #[must_use]
    pub fn todo_at(self, place: &str) -> Self {
        self.with(|beside| beside.place = quoted(place))
    }

    /// The problem, with `remedy` to try where those before it did not help.
    #[must_use]
    pub fn or_try(self, remedy: Remedy) -> Self {
        self.with(|beside| beside.others.push(remedy))
    }

    /// The problem, with what each step of the work it ended came to, in the
    /// order of the work and in place of any it was given before.
    ///
    /// ```
    /// use lunarlight_problem::{Came, Problem, Step};
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 502, title: "Not sent", docs: "Try again." }
    /// }
    ///
    /// let problem = Problem::new(ACME_E0001, "The order was not sent.", "m", "t").with_steps([
    ///     Step::new("charge", Came::Done).lasting(),
    ///     Step::new("label", Came::Failed).because("unreachable"),
    ///     Step::new("mail", Came::NotReached),
    /// ]);
    /// assert!(problem.document().ends_with(
    ///     r#""steps":[{"name":"charge","came":"done","lasting":true},{"name":"label","came":"failed","because":"unreachable"},{"name":"mail","came":"not_reached"}]}"#
    /// ));
    /// ```
    #[must_use]
    pub fn with_steps(self, steps: impl IntoIterator<Item = Step>) -> Self {
        self.with(|beside| beside.steps = steps.into_iter().collect())
    }

    /// The problem, with what it holds beside its explanation as `change`
    /// leaves it.
    fn with(mut self, change: impl FnOnce(&mut Beside)) -> Self {
        change(self.beside.get_or_insert_default());
        self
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
    /// A refused member takes the problem with it: where the caller
    /// still answers with the problem, as with one built of request data,
    /// [`try_member`](Self::try_member) leaves it as it was.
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
        self.try_member(name, value)?;
        Ok(self)
    }

    /// Adds the member `name` of `value` to the problem, as
    /// [`with_member`](Self::with_member) does, and leaves the problem as
    /// it was where the member is refused, so that the caller still has it
    /// to answer with.
    ///
    /// ```
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = { status: 422, title: "Refused", docs: "Fix the form." }
    /// }
    ///
    /// let mut problem = lunarlight_problem::Problem::new(ACME_E0001, "w", "m", "t");
    /// assert!(problem.try_member("errors", "[{\"pointer\":\"/name\"}]").is_ok());
    /// assert!(problem.try_member("errors", "[]").is_err());
    /// assert_eq!(problem.members().count(), 1);
    /// ```
    ///
    /// # Errors
    ///
    /// [`MemberError`], for the reasons [`with_member`](Self::with_member)
    /// gives.
    pub fn try_member(&mut self, name: &str, value: &str) -> Result<(), MemberError> {
        match &mut self.beside {
            Some(held) => held.members.add(name, value),
            None => {
                let mut members = Members::default();
                members.add(name, value)?;
                self.beside = Some(Box::new(Beside {
                    members,
                    ..Beside::default()
                }));
                Ok(())
            }
        }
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
    /// a problem is told in one language, its other
    /// [remedies](Self::remedies) and the names of its [steps](Self::steps)
    /// too. A remedy that is no message leaves the whole as it was; a step
    /// that is none is called by an id, which stands.
    ///
    /// Its title is told too, where its code names the id of one, and so is
    /// each problem that led to it: where one of those is not, the whole
    /// stays as it was. [`is_told_whole`](Self::is_told_whole) says whether
    /// every title was.
    ///
    /// All else is as it was, what the sentences say in no language and the
    /// detail with it, so the log of a problem is written from the one this
    /// was made of.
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
        let said = self.beside.as_ref()?.said.as_ref()?;
        let [what, means, todo] =
            [&said.what, &said.means, &said.todo].map(|sentence| sentence.told(say));
        let mut translated = self.clone();
        translated.what = what?.into_boxed_str();
        translated.means = means?.into_boxed_str();
        translated.todo = todo?.into_boxed_str();
        // What it says is kept there, so it is there.
        let beside = translated.beside.as_mut()?;
        let others = beside.others.iter().map(|remedy| remedy.translated(say));
        beside.others = others.collect::<Option<_>>()?;
        let steps = beside.steps.iter().map(|step| step.translated(say));
        beside.steps = steps.collect::<Option<_>>()?;
        if let Some(id) = self.code.declaration().title_id {
            let title = say(&Said::new(id))?.into_boxed_str();
            translated = translated.with(|beside| beside.title = Some(title));
        }
        if let Some(cause) = &mut translated.cause {
            **cause = cause.translated(say)?;
        }
        Some(translated)
    }

    /// Whether each part of its document a person reads is a message, its
    /// title and those of the problems that led to it among them, so that
    /// all of it is in the language it is [`translated`](Self::translated)
    /// into, and `Content-Language` may say so.
    #[must_use]
    pub fn is_told_whole(&self) -> bool {
        self.said().is_some()
            && self.code.declaration().title_id.is_some()
            && self.cause().is_none_or(Self::is_told_whole)
    }

    /// Its title: its code's, in the language the problem is told in.
    #[must_use]
    pub fn title(&self) -> &str {
        let told = self
            .beside
            .as_ref()
            .and_then(|beside| beside.title.as_deref());
        told.unwrap_or(self.code.declaration().title)
    }

    /// What its technical detail says in no language, where it is a message,
    /// given by [`detailed`](Self::detailed). As the detail itself, it is
    /// in no document.
    #[must_use]
    pub fn detail_said(&self) -> Option<&Said<'static>> {
        Some(self.beside.as_ref()?.detail.as_ref()?.said())
    }

    /// Its remedies, where they say more than its `todo` does.
    fn told_remedies(&self) -> Option<Vec<Remedy>> {
        let beside = self.beside.as_ref()?;
        (beside.place.is_some() || !beside.others.is_empty()).then(|| self.remedies())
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

    /// What to do about it: the first of its [remedies](Self::remedies).
    #[must_use]
    pub fn todo(&self) -> &str {
        &self.todo
    }

    /// Each thing to do about it, the most likely first: what
    /// [`todo`](Self::todo) says, and each given with
    /// [`or_try`](Self::or_try).
    #[must_use]
    pub fn remedies(&self) -> Vec<Remedy> {
        let beside = self.beside.as_deref();
        let first = Remedy {
            action: self.todo.clone(),
            place: beside.and_then(|beside| beside.place.clone()),
            said: self.said().map(|said| said.todo.clone()),
        };
        let others = beside.map(|beside| beside.others.as_slice());
        let others = others.unwrap_or_default().iter().cloned();
        std::iter::once(first).chain(others).collect()
    }

    /// Where it stands: what the reader can do about it, unless it was said
    /// to stand elsewhere.
    #[must_use]
    pub fn state(&self) -> State {
        let beside = self.beside.as_deref();
        beside.map_or_else(State::default, |beside| beside.state)
    }

    /// What each step of the work it ended came to, in the order of the
    /// work, or none where it ended no work of steps.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        let beside = self.beside.as_deref();
        beside.map_or(&[], |beside| beside.steps.as_slice())
    }

    /// Whether its document says that it has a detail which is not in it:
    /// where it [marks](Self::marking_detail) one and has one.
    #[must_use]
    pub fn marks_detail(&self) -> bool {
        self.detail.is_some() && self.beside.as_ref().is_some_and(|beside| beside.marking)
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
        self.write(serializer, self.marks_detail())
    }
}

/// A problem that led to another, as the other's document holds it: whether
/// it has a detail is not said there, as whoever answers marks their own.
struct Cause<'p>(&'p Problem);

impl Serialize for Cause<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.write(serializer, false)
    }
}

impl Problem {
    /// Its document, which says that it has a detail where it is `marked`.
    fn write<S: Serializer>(&self, serializer: S, marked: bool) -> Result<S::Ok, S::Error> {
        let declared = self.code.declaration();
        // A map, as the names of its extension members are the caller's.
        let mut document = serializer.serialize_map(None)?;
        document.serialize_entry("type", declared.uri().as_str())?;
        document.serialize_entry("title", self.title())?;
        document.serialize_entry("status", &declared.status)?;
        document.serialize_entry("detail", self.what())?;
        document.serialize_entry("code", declared.code)?;
        document.serialize_entry("means", self.means())?;
        document.serialize_entry("todo", self.todo())?;
        document.serialize_entry("severity", declared.severity.as_str())?;
        // Only where there is something to say: a member that is there with
        // nothing in it reads as a wait of no time, or a cause that is empty.
        if self.state() != State::default() {
            document.serialize_entry("state", self.state().as_str())?;
        }
        if let Some(wait) = self.retry_after {
            document.serialize_entry("retry_after", &wait.as_secs())?;
        }
        if let Some(remedies) = self.told_remedies() {
            document.serialize_entry("remedies", &remedies)?;
        }
        if !self.steps().is_empty() {
            document.serialize_entry("steps", self.steps())?;
        }
        if marked {
            document.serialize_entry("detail_withheld", &true)?;
        }
        if let Some(said) = self.said() {
            document.serialize_entry("message", &Titled(declared.title_id, said))?;
        }
        if let Some(cause) = self.cause() {
            document.serialize_entry("cause", &Cause(cause))?;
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
