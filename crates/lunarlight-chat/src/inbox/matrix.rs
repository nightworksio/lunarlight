//! What a homeserver pushes to an application service: a transaction of
//! events, of which the messages that start with a command's prefix are
//! read (<https://spec.matrix.org/latest/application-service-api/#put_matrixappv1transactionstxnid>).
//! Matrix has no buttons: a member presses one by giving its command.

use jiff::Timestamp;
use lunarlight_json::{Node, Value};

use super::{Command, Context, Interaction, MOST_DELIVERY_BYTES, Reply, To, document, user_id};
use crate::answer::shaped;
use crate::history::{at, list_at, text_at};
use crate::request::MATRIX_MESSAGE;
use crate::target::room_id;
use crate::vendor::Vendor;
use crate::write::{MATRIX_REPLACE, MATRIX_THREAD};

/// The kind of message a member writes as text.
const TEXT: &str = "m.text";

/// Whose messages are the inbox's own, and give no command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Own {
    /// The user of this id.
    Id(String),
    /// The user of this localpart, whatever its server is named: every
    /// user of that localpart is passed over, so that one of another
    /// server gives no command either.
    Local(String),
}

impl Own {
    /// Whether `sender`, a user's id, is the inbox's own.
    pub(super) fn sent(&self, sender: &str) -> bool {
        match self {
            Self::Id(id) => sender == id,
            Self::Local(local) => sender
                .strip_prefix('@')
                .and_then(|rest| rest.split_once(':'))
                .is_some_and(|(named, _)| named == local),
        }
    }

    /// Its id, where the whole of it is known.
    pub(super) fn id(&self) -> Option<&str> {
        match self {
            Self::Id(id) => Some(id),
            Self::Local(_) => None,
        }
    }
}

/// The commands of the transaction `body`: each text message that starts
/// with the word `prefix`, sent by anyone but `own`, in the order they were
/// sent. An edit is passed over, so a command is not given again by
/// correcting a typo in it. None where it is no transaction.
pub(super) fn read(prefix: &str, own: &Own, body: &[u8]) -> Option<Vec<Interaction>> {
    let read = document(body, MOST_DELIVERY_BYTES)?;
    let events: Vec<Node<'_>> = list_at(&read.root(), "events")?.collect();
    Some(
        events
            .iter()
            .filter_map(|event| {
                let room = text_at(event, "room_id")?;
                command(prefix, own, room, event)
            })
            .collect(),
    )
}

/// The command the event `event` in the room `room` gives, where it is
/// one.
pub(super) fn command(
    prefix: &str,
    own: &Own,
    room: &str,
    event: &Node<'_>,
) -> Option<Interaction> {
    if text_at(event, "type") != Some(MATRIX_MESSAGE) {
        return None;
    }
    let sender = text_at(event, "sender").filter(|sender| user_id(sender) && !own.sent(sender))?;
    let room = Some(room).filter(|room| room_id(room))?;
    let id = text_at(event, "event_id").filter(|id| shaped(Vendor::Matrix, id))?;
    let content = at(event, "content")?;
    if text_at(&content, "msgtype") != Some(TEXT) {
        return None;
    }
    let relation = at(&content, "m.relates_to");
    let kind = relation
        .as_ref()
        .and_then(|relation| text_at(relation, "rel_type"));
    if kind == Some(MATRIX_REPLACE) {
        return None;
    }
    let rest = text_at(&content, "body")?.strip_prefix(prefix)?;
    if !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None;
    }
    let thread = relation
        .as_ref()
        .filter(|_| kind == Some(MATRIX_THREAD))
        .and_then(|relation| text_at(relation, "event_id"))
        .filter(|root| shaped(Vendor::Matrix, root));
    // A message in a thread names the thread's latest as the message it
    // replies to, falling back for a client that shows no threads, and
    // that replies to nothing
    // (<https://spec.matrix.org/latest/client-server-api/#fallback-for-unthreaded-clients>).
    let falling_back = relation
        .as_ref()
        .and_then(|relation| at(relation, "is_falling_back"))
        .is_some_and(|flag| matches!(flag.value(), Value::Bool(true)));
    let replies_to = relation
        .as_ref()
        .and_then(|relation| at(relation, "m.in_reply_to"))
        .and_then(|replied| text_at(&replied, "event_id"))
        .filter(|replied| shaped(Vendor::Matrix, replied))
        .filter(|_| !(thread.is_some() && falling_back));
    let received = at(event, "origin_server_ts").and_then(|written| match written.value() {
        Value::Number(millis) => millis.parse::<i64>().ok(),
        _ => None,
    });
    Some(Interaction::Command(Command {
        name: Some(prefix.to_owned()),
        text: rest.trim().to_owned(),
        options: Vec::new(),
        place: room.to_owned(),
        user: sender.to_owned(),
        reply: Reply {
            to: To::Matrix {
                room: room.to_owned(),
                event: id.to_owned(),
                thread: thread.map(ToOwned::to_owned),
            },
        },
        context: Context::default(),
        replies_to: replies_to.map(ToOwned::to_owned),
        thread: thread.map(ToOwned::to_owned),
        at: received.and_then(|millis| Timestamp::from_millisecond(millis).ok()),
    }))
}
