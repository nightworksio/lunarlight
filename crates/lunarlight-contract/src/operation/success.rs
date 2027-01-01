//! What an operation answers with: on success, and where it refuses.

use crate::media::{EVERY, FILE};

/// The content types of a file of any: the bytes of anything, and the
/// range of every type.
const ANY: [&str; 2] = [FILE, EVERY];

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
