//! A message of an application's own type, written as JSON and read back,
//! and the envelope a host's queue carries it in.

use std::fmt;

use lunarlight_json::{New, Node, Options, Step, parse_unique, quoted};
use lunarlight_secret::withheld::Quoted;

use crate::name::{MessageId, QueueName};
use crate::tries::Aside;

/// A type of the application's that a queue carries.
///
/// It is written as JSON and read back from it through `lunarlight-json`,
/// so a message is the same text on every host, and a message sent by one
/// version of an application is read by the next where the two agree on
/// its fields.
///
/// ```
/// use lunarlight_json::{New, Node, Step};
/// use lunarlight_moth_queue::{Message, Unfit};
///
/// /// A page to fetch again.
/// struct Refetch {
///     url: String,
/// }
///
/// impl Message for Refetch {
///     fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
///         write(&New::Object(vec![("url", New::String(&self.url))]))
///     }
///
///     fn read(node: Node<'_>) -> Result<Self, Unfit> {
///         let url = node.get(Step::Key("url")).and_then(|url| url.as_str());
///         let url = url.ok_or_else(|| Unfit::new("it has no url"))?;
///         Ok(Self { url: url.to_owned() })
///     }
/// }
/// ```
pub trait Message: Sized + Send {
    /// The message as a JSON value, handed to `write`, which answers what
    /// the queue keeps of it. A value borrows what it writes, so a number
    /// is spelled in a text that lives while `write` runs.
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R;

    /// The message `node` holds, the value [`json`](Self::json) wrote.
    ///
    /// # Errors
    ///
    /// [`Unfit`] where it holds no such message: a field missing, or of
    /// another type.
    fn read(node: Node<'_>) -> Result<Self, Unfit>;
}

/// `message` as compact JSON, the text a queue keeps.
pub(crate) fn written<M: Message>(message: &M) -> String {
    message.json(compact)
}

/// `value` as compact JSON, whatever the lifetime of what it borrows: the
/// method alone names one.
fn compact(value: &New<'_>) -> String {
    value.compact()
}

/// The message `json` holds, each member of each object named once: of
/// two with one name, which is meant cannot be told, and a queue anyone
/// may send to is read by no reader that takes either.
pub(crate) fn read<M: Message>(json: &str) -> Result<M, Unreadable> {
    let document = parse_unique(json, &Options::new()).map_err(Unreadable::new)?;
    M::read(document.root()).map_err(Unreadable::new)
}

/// Why a value read is not the message its queue takes.
///
/// Its reason is the application's, and may quote the message; every
/// credential in it is withheld when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit(Quoted);

impl Unfit {
    /// The value is no message, for `reason`.
    #[must_use]
    pub fn new(reason: impl fmt::Display) -> Self {
        Self(Quoted::new(reason))
    }

    /// Why, as it was kept.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.0.as_str()
    }

    /// The kind of the error, `unfit`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unfit"
    }
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the value is not a message its queue takes: {}", self.0)
    }
}

impl std::error::Error for Unfit {}

/// Why a delivery could not be read: its body is no envelope, its message
/// no JSON, or its JSON no message of its queue's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable(Quoted);

impl Unreadable {
    pub(crate) fn new(reason: impl fmt::Display) -> Self {
        Self(Quoted::new(reason))
    }

    /// Why, as it was kept.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.0.as_str()
    }

    /// The kind of the error, `unreadable`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unreadable"
    }
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Unreadable {}

/// The id and the message in one body, as `{"id":…,"message":…}`, for a
/// host whose queue carries one body and nothing beside it.
pub(crate) fn envelope(id: &MessageId, json: &str) -> String {
    New::Object(vec![
        ("id", New::String(id.as_str())),
        ("message", New::Raw(json)),
    ])
    .compact()
}

/// The id and the message's JSON that `text` holds as [`envelope`] writes
/// them. A member it does not name is passed over, so a later version may
/// add one; a member written twice is refused, as which one is meant
/// cannot be told.
pub(crate) fn opened(text: &str) -> Result<(MessageId, String), Unreadable> {
    let document = parse_unique(text, &Options::new()).map_err(Unreadable::new)?;
    let root = document.root();
    let member = |name| root.get(Step::Key(name));
    let id = member("id").and_then(|id| id.as_str());
    let id = id.ok_or_else(|| Unreadable::new("the envelope has no id"))?;
    let id = MessageId::new(id).map_err(Unreadable::new)?;
    let message =
        member("message").ok_or_else(|| Unreadable::new("the envelope has no message"))?;
    Ok((id, message.raw().to_owned()))
}

/// A message set aside: its queue, its id, its message as JSON, how many
/// times it was tried, and why it was set aside.
///
/// A host whose dead letters are a queue of their own sends each as
/// [`envelope`](Self::envelope) writes it; a queue kept in a table keeps
/// them in its table.
#[derive(Clone, PartialEq, Eq)]
pub struct DeadLetter {
    queue: QueueName,
    id: MessageId,
    json: String,
    attempts: u32,
    aside: Aside,
}

/// The message is shown by its length alone: it is the application's, and
/// may hold a person's address or a credential.
impl fmt::Debug for DeadLetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeadLetter")
            .field("queue", &self.queue)
            .field("id", &self.id)
            .field("json", &format_args!("{} bytes", self.json.len()))
            .field("attempts", &self.attempts)
            .field("aside", &self.aside)
            .finish()
    }
}

impl DeadLetter {
    /// The message `id` of `queue`, whose JSON is `json`, set aside after
    /// `attempts` tries as `aside` says.
    ///
    /// `json` is one JSON value, the message as it was read, which
    /// [`envelope`](Self::envelope) writes into the letter as it is; a body
    /// that could not be read as one is set aside by
    /// [`unread`](Self::unread).
    #[must_use]
    pub const fn new(
        queue: QueueName,
        id: MessageId,
        json: String,
        attempts: u32,
        aside: Aside,
    ) -> Self {
        Self {
            queue,
            id,
            json,
            attempts,
            aside,
        }
    }

    /// The message `id` of `queue`, whose `body` could not be read as a
    /// message, set aside after `attempts` tries as `aside` says. Its
    /// letter keeps the body as a JSON string, or `null` where it is no
    /// text, so that the letter is JSON whatever the body was.
    #[must_use]
    pub fn unread(
        queue: QueueName,
        id: MessageId,
        body: Option<&str>,
        attempts: u32,
        aside: Aside,
    ) -> Self {
        let json = body.map_or_else(|| "null".to_owned(), quoted);
        Self::new(queue, id, json, attempts, aside)
    }

    /// The queue it was sent to.
    #[must_use]
    pub const fn queue(&self) -> &QueueName {
        &self.queue
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// The message, as JSON.
    #[must_use]
    pub fn json(&self) -> &str {
        &self.json
    }

    /// How many times it was tried.
    #[must_use]
    pub const fn attempts(&self) -> u32 {
        self.attempts
    }

    /// Why it was set aside.
    #[must_use]
    pub const fn aside(&self) -> &Aside {
        &self.aside
    }

    /// The letter as one body, for a host whose dead letters are a queue of
    /// their own:
    /// `{"queue":…,"id":…,"message":…,"attempts":…,"aside":…,"reason":…}`,
    /// `aside` the name of its [`AsideKind`](crate::AsideKind).
    #[must_use]
    pub fn envelope(&self) -> String {
        let attempts = self.attempts.to_string();
        New::Object(vec![
            ("queue", New::String(self.queue.as_str())),
            ("id", New::String(self.id.as_str())),
            ("message", New::Raw(&self.json)),
            ("attempts", New::Number(&attempts)),
            ("aside", New::String(self.aside.kind().name())),
            ("reason", New::String(self.aside.reason())),
        ])
        .compact()
    }
}

#[cfg(test)]
mod tests;
