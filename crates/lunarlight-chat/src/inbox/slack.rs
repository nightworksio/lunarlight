//! What Slack posts: a slash command, as a form, or a press of a button,
//! as the JSON a form's `payload` carries
//! (<https://docs.slack.dev/interactivity/implementing-slash-commands>,
//! <https://docs.slack.dev/reference/interaction-payloads/block_actions-payload>).

use lunarlight_secret::Secret;

use super::{Command, Interaction, MOST_DELIVERY_BYTES, Press, Reply, To, document, given};
use crate::history::{at, text_at};

/// What a command's or a press's response URL is called where it is held.
pub(super) const RESPONSE_URL: &str = "a Slack response URL";
/// The type of the payload a press of a button in a message carries.
const BLOCK_ACTIONS: &str = "block_actions";

/// What the form `body` asks: Slack's check of its certificate, a slash
/// command, or a press carried in its `payload`, each answered through a
/// response URL under `hooks`. None where it is no form Slack posts, names
/// a field twice, or names no channel, member or response URL of Slack's.
pub(super) fn read(hooks: &str, body: &[u8]) -> Option<Interaction> {
    if body.len() > MOST_DELIVERY_BYTES {
        return None;
    }
    let fields: Vec<(String, String)> = form_urlencoded::parse(body)
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    // A field named twice is read one way by one reader and another way by
    // the next, so none is read.
    let twice = fields.iter().enumerate().any(|(index, (name, _))| {
        fields
            .iter()
            .skip(index.saturating_add(1))
            .any(|(other, _)| other == name)
    });
    if twice {
        return None;
    }
    let field = |name: &str| {
        fields
            .iter()
            .find(|(given, _)| given == name)
            .map(|(_, value)| value.as_str())
    };
    if field("ssl_check") == Some("1") {
        return Some(Interaction::Ping);
    }
    if let Some(payload) = field("payload") {
        return pressed(hooks, payload);
    }
    let name = given(field("command"))?;
    Some(Interaction::Command(Command {
        name: Some(name.to_owned()),
        text: field("text").unwrap_or_default().trim().to_owned(),
        options: Vec::new(),
        place: given(field("channel_id"))?.to_owned(),
        user: given(field("user_id"))?.to_owned(),
        reply: reply(hooks, field("response_url"))?,
    }))
}

/// What the press `payload` asks: its first action, on the message its
/// container names. A payload of another type, such as a dialog's, is
/// read as [`Interaction::Other`].
fn pressed(hooks: &str, payload: &str) -> Option<Interaction> {
    let read = document(payload.as_bytes(), MOST_DELIVERY_BYTES)?;
    let root = read.root();
    if text_at(&root, "type") != Some(BLOCK_ACTIONS) {
        return Some(Interaction::Other);
    }
    let action = at(&root, "actions")?.children().next()?;
    let id = |name: &str| given(at(&root, name).and_then(|object| text_at(&object, "id")));
    let value = text_at(&action, "value")
        .or_else(|| at(&action, "selected_option").and_then(|option| text_at(&option, "value")));
    let message =
        at(&root, "container").and_then(|container| text_at(&container, "message_ts"));
    Some(Interaction::Press(Press {
        action: given(text_at(&action, "action_id"))?.to_owned(),
        value: value.map(ToOwned::to_owned),
        message: given(message).map(ToOwned::to_owned),
        place: id("channel")?.to_owned(),
        user: id("user")?.to_owned(),
        reply: reply(hooks, text_at(&root, "response_url"))?,
    }))
}

/// The answer through the response URL `url`, where it lies under `hooks`
/// and is printable ASCII: an answer goes to Slack alone, whatever a
/// delivery names.
fn reply(hooks: &str, url: Option<&str>) -> Option<Reply> {
    let url = url.filter(|url| {
        url.strip_prefix(hooks)
            .is_some_and(|rest| rest.len() > 1 && rest.starts_with('/'))
            && url.bytes().all(|byte| byte.is_ascii_graphic())
    })?;
    Some(Reply {
        to: To::Slack {
            url: Secret::named(RESPONSE_URL, url.to_owned()),
        },
    })
}
