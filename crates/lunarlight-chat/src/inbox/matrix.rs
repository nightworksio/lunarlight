//! What a homeserver pushes to an application service: a transaction of
//! events, of which the messages that start with a command's prefix are
//! read (<https://spec.matrix.org/latest/application-service-api/#put_matrixappv1transactionstxnid>).
//! Matrix has no buttons: a member presses one by giving its command.

use lunarlight_json::Node;

use super::{Command, Interaction, MOST_DELIVERY_BYTES, Reply, To, document, user_id};
use crate::answer::shaped;
use crate::history::{at, text_at};
use crate::request::MATRIX_MESSAGE;
use crate::target::room_id;
use crate::vendor::Vendor;
use crate::write::{MATRIX_REPLACE, MATRIX_THREAD};

/// The kind of message a member writes as text.
const TEXT: &str = "m.text";

/// The commands of the transaction `body`: each text message that starts
/// with the word `prefix`, sent by anyone but `own`, in the order they were
/// sent. An edit is passed over, so a command is not given again by
/// correcting a typo in it. None where it is no transaction.
pub(super) fn read(prefix: &str, own: &str, body: &[u8]) -> Option<Vec<Interaction>> {
    let read = document(body, MOST_DELIVERY_BYTES)?;
    let events: Vec<Node<'_>> = at(&read.root(), "events")?.children().collect();
    Some(
        events
            .iter()
            .filter_map(|event| command(prefix, own, event))
            .collect(),
    )
}

/// The command the event `event` gives, where it is one.
fn command(prefix: &str, own: &str, event: &Node<'_>) -> Option<Interaction> {
    if text_at(event, "type") != Some(MATRIX_MESSAGE) {
        return None;
    }
    let sender = text_at(event, "sender").filter(|sender| user_id(sender) && *sender != own)?;
    let room = text_at(event, "room_id").filter(|room| room_id(room))?;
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
    }))
}
