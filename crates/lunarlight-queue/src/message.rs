//! A message of an application's own type, written as JSON and read back,
//! and the letter one that was set aside is kept as.

use std::fmt;

use lunarlight_cloudevents::{SPEC_VERSION, Value};
use lunarlight_json::{New, Node, Options, parse_unique};
use lunarlight_secret::withheld::Quoted;

use crate::event::opened;
use crate::messages;
use crate::name::{MessageId, QueueName};
use crate::tries::Aside;

/// A type of the application's that a queue carries.
///
/// It is the data of an event, written as JSON and read back from it
/// through `lunarlight-json`, so a message is the same text on every host, and a message sent by one
/// version of an application is read by the next where the two agree on
/// its fields.
///
/// ```
/// use lunarlight_json::{New, Node, Step};
/// use lunarlight_queue::{Message, Unfit};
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

/// `message` as compact JSON, the data of the event a queue carries.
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

impl Unfit {
    fn message(&self) -> lunarlight_said::Message<'_> {
        messages::unfit(self.reason())
    }
}

lunarlight_said::says!(Unfit);

impl std::error::Error for Unfit {}

/// Why a delivery could not be read: its body is no event, its data no
/// JSON, or its JSON no message of its queue's.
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

impl Unreadable {
    fn message(&self) -> lunarlight_said::Message<'_> {
        messages::unreadable(self.reason())
    }
}

lunarlight_said::says!(Unreadable);

impl std::error::Error for Unreadable {}

/// The type of the event a dead letter is where the body that was set
/// aside is no event: its data is that body as a JSON string, or `null`
/// where it was no text. A queue of dead letters takes it through
/// [`Envelope::also`](crate::Envelope::also).
pub const UNREAD: &str = "io.nightworks.lunarlight.queue.unread";

/// The extension of a dead letter that names the queue it was set aside
/// from.
pub const DEAD_QUEUE: &str = "deadqueue";

/// The extension of a dead letter that says how many times it was tried.
pub const DEAD_ATTEMPTS: &str = "deadattempts";

/// The extension of a dead letter that names the
/// [`AsideKind`](crate::AsideKind) it was set aside for.
pub const DEAD_ASIDE: &str = "deadaside";

/// The extension of a dead letter that says why it was set aside.
pub const DEAD_REASON: &str = "deadreason";

/// A message set aside: its queue, its id, the body its queue carried, how
/// many times it was tried, and why it was set aside.
///
/// A host whose dead letters are a queue of their own sends each as
/// [`envelope`](Self::envelope) writes it; a queue kept in a table keeps
/// them in its table.
#[derive(Clone, PartialEq, Eq)]
pub struct DeadLetter {
    queue: QueueName,
    id: MessageId,
    body: Option<String>,
    attempts: u32,
    aside: Aside,
}

/// The body is shown by its length alone: it is the application's, and may
/// hold a person's address or a credential.
impl fmt::Debug for DeadLetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bytes = self.body.as_deref().map_or(0, str::len);
        f.debug_struct("DeadLetter")
            .field("queue", &self.queue)
            .field("id", &self.id)
            .field("body", &format_args!("{bytes} bytes"))
            .field("attempts", &self.attempts)
            .field("aside", &self.aside)
            .finish()
    }
}

impl DeadLetter {
    /// The message `id` of `queue`, which carried it as `body`, set aside
    /// after `attempts` tries as `aside` says. `body` is what the queue
    /// carried, an event or not, and none where it was no text.
    #[must_use]
    pub const fn new(
        queue: QueueName,
        id: MessageId,
        body: Option<String>,
        attempts: u32,
        aside: Aside,
    ) -> Self {
        Self {
            queue,
            id,
            body,
            attempts,
            aside,
        }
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

    /// What its queue carried, where it was a text: the event it is, or
    /// whatever else was sent.
    #[must_use]
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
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
    /// their own: the event that was set aside, with [`DEAD_QUEUE`],
    /// [`DEAD_ATTEMPTS`], [`DEAD_ASIDE`] and [`DEAD_REASON`] among its
    /// extensions. So whoever reads events reads it, and moved back to its
    /// queue as it is, it is the message it was.
    ///
    /// A body that is no event is the data of one of the type [`UNREAD`],
    /// whose source is the queue's name, under the letter's id.
    #[must_use]
    pub fn envelope(&self) -> String {
        let attempts = i32::try_from(self.attempts).unwrap_or(i32::MAX);
        let reason = attributable(self.aside.reason());
        let told: [(&str, Value); 4] = [
            (DEAD_QUEUE, self.queue.as_str().into()),
            (DEAD_ATTEMPTS, attempts.into()),
            (DEAD_ASIDE, self.aside.kind().name().into()),
            (DEAD_REASON, reason.as_str().into()),
        ];
        if let Some(Ok(event)) = self.body().map(opened) {
            // Each is an extension an event may have, so none is refused.
            let letter = told.into_iter().fold(event, |event, (name, value)| {
                event.clone().with_extension(name, value).unwrap_or(event)
            });
            return letter.to_json();
        }
        let attempts = attempts.to_string();
        New::Object(vec![
            ("specversion", New::String(SPEC_VERSION)),
            ("id", New::String(self.id.as_str())),
            ("source", New::String(self.queue.as_str())),
            ("type", New::String(UNREAD)),
            (DEAD_ASIDE, New::String(self.aside.kind().name())),
            (DEAD_ATTEMPTS, New::Number(&attempts)),
            (DEAD_QUEUE, New::String(self.queue.as_str())),
            (DEAD_REASON, New::String(&reason)),
            ("data", self.body().map_or(New::Null, New::String)),
        ])
        .compact()
    }
}

/// `reason` as an attribute of an event holds a text: a line's end, any
/// other control character and a code point that is no character each a
/// space.
fn attributable(reason: &str) -> String {
    let refused = |character: char| {
        let last = u32::from(character) & 0xFFFF;
        character.is_control() || last >= 0xFFFE || ('\u{FDD0}'..='\u{FDEF}').contains(&character)
    };
    reason.replace(refused, " ")
}

#[cfg(test)]
mod tests;
