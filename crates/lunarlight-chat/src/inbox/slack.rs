//! What Slack posts: a slash command, as a form, or a press of a button,
//! as the JSON a form's `payload` carries
//! (<https://docs.slack.dev/interactivity/implementing-slash-commands>,
//! <https://docs.slack.dev/reference/interaction-payloads/block_actions-payload>).

use lunarlight_http::form::{Form, Limits};
use lunarlight_secret::Secret;

use super::{
    Command, Context, Interaction, MOST_DELIVERY_BYTES, Press, Reply, To, document, given, id_of,
    under,
};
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
    let form = Form::read(body, Limits::new().bytes(MOST_DELIVERY_BYTES)).ok()?;
    // A field named twice is read one way by one reader and another way by
    // the next, so none is read.
    if form.repeated().is_some() {
        return None;
    }
    let field = |name: &str| {
        form.get(name)
            .ok()
            .flatten()
            .map(|value| value.expose().as_str())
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
        context: context(id_of(field("team_id")), id_of(field("enterprise_id"))),
        replies_to: None,
        thread: None,
        at: None,
    }))
}

/// What the press `payload` asks: its first action, on the message its
/// container names. A payload of another type, such as a dialog's, is
/// read as [`Interaction::Other`]; one that is no JSON object is none.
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
    let message = at(&root, "container").and_then(|container| text_at(&container, "message_ts"));
    Some(Interaction::Press(Press {
        action: given(text_at(&action, "action_id"))?.to_owned(),
        value: value.map(ToOwned::to_owned),
        message: given(message).map(ToOwned::to_owned),
        place: id("channel")?.to_owned(),
        user: id("user")?.to_owned(),
        reply: reply(hooks, text_at(&root, "response_url"))?,
        context: context(id_of(id("team")), id_of(id("enterprise"))),
    }))
}

/// Where a command or a press was given: the workspace `team` and the
/// Enterprise Grid organization `enterprise` it is of, each where Slack
/// names it. A press sent to an app installed across an organization may
/// name no workspace, whose channel then tells it.
fn context(team: Option<String>, enterprise: Option<String>) -> Context {
    Context {
        workspace: team,
        enterprise,
        ..Context::default()
    }
}

/// The answer through the response URL `url`, where a path below `hooks`
/// is: an answer goes to Slack alone, whatever a delivery names.
fn reply(hooks: &str, url: Option<&str>) -> Option<Reply> {
    let url = url.filter(|url| under(url, hooks).is_some_and(|path| path.len() > 1))?;
    Some(Reply {
        to: To::Slack {
            url: Secret::named(RESPONSE_URL, url.to_owned()),
        },
    })
}
