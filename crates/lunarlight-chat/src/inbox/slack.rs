//! What Slack sends: a slash command, as a form, or a press of a button,
//! as the JSON a form's `payload` carries
//! (<https://docs.slack.dev/interactivity/implementing-slash-commands>,
//! <https://docs.slack.dev/reference/interaction-payloads/block_actions-payload>).
//!
//! An app in Socket Mode has no endpoint, and is handed the same over its
//! own connection: an envelope whose payload is the command's fields as a
//! JSON object, or the press's JSON as it is
//! (<https://docs.slack.dev/apis/events-api/using-socket-mode/>).

use lunarlight_gateway::slack::Envelope;
use lunarlight_http::form::{Form, Limits};
use lunarlight_secret::Secret;

use super::{
    Command, Context, Inbox, Interaction, MOST_DELIVERY_BYTES, Press, Reply, Taking, To, document,
    given, id_of, under,
};
use crate::error::{Error, Kind};
use crate::history::{at, text_at};

/// What a command's or a press's response URL is called where it is held.
pub(super) const RESPONSE_URL: &str = "a Slack response URL";
/// The type of the payload a press of a button in a message carries.
const BLOCK_ACTIONS: &str = "block_actions";
/// The kind of the envelope that carries a slash command.
const SLASH_COMMANDS: &str = "slash_commands";
/// The kind of the envelope that carries a press, a dialog's among them.
const INTERACTIVE: &str = "interactive";

impl Inbox {
    /// What a Socket Mode envelope asks, which the app's own session
    /// received: `envelope`, as `lunarlight-gateway`'s Slack session handed
    /// it over. The connection its app-level token opened vouches for it,
    /// so it is read with no signature. An [`Envelope`] is made by nothing
    /// but a session reading a frame of its own connection, so no payload
    /// from elsewhere can be passed off as one; and a body posted to an
    /// endpoint, which Slack signs, is read by [`read`](Self::read) alone.
    ///
    /// A slash command and each action of a press are read as one posted
    /// is. An envelope of another kind, an event's among them, is
    /// [`Interaction::Other`]: a session hands over every one, and each is
    /// acknowledged by its id through the session within three seconds,
    /// whatever it carries, one that is not read too. It takes no body, so
    /// the [`acknowledgement`](Self::acknowledgement) of a post has no part
    /// in it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Slack;
    /// [`Kind::Unread`] where the payload is not what Slack sends in, as
    /// [`read`](Self::read) refuses one posted.
    pub fn read_envelope(&self, envelope: &Envelope) -> Result<Vec<Interaction>, Error> {
        let vendor = self.vendor();
        let Taking::Slack { hooks } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        enveloped(hooks, envelope.kind(), envelope.payload())
            .ok_or_else(|| Error::of(Kind::Unread, vendor))
    }
}

/// What the form `body` asks: Slack's check of its certificate, a slash
/// command, or the actions of a press carried in its `payload`, each
/// answered through a response URL under `hooks`. None where it is no form
/// Slack posts, names a field twice, or names no channel, member or
/// response URL of Slack's.
pub(super) fn read(hooks: &str, body: &[u8]) -> Option<Vec<Interaction>> {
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
        return Some(vec![Interaction::Ping]);
    }
    if let Some(payload) = field("payload") {
        return pressed(hooks, payload);
    }
    commanded(hooks, field)
}

/// What the envelope of `kind` that carries `payload` asks, answered
/// through a response URL under `hooks`. None where a command or a press is
/// not one Slack sends.
fn enveloped(hooks: &str, kind: &str, payload: &str) -> Option<Vec<Interaction>> {
    match kind {
        SLASH_COMMANDS => {
            let read = document(payload.as_bytes(), MOST_DELIVERY_BYTES)?;
            let root = read.root();
            commanded(hooks, |name: &str| text_at(&root, name))
        }
        INTERACTIVE => pressed(hooks, payload),
        _ => Some(vec![Interaction::Other]),
    }
}

/// The slash command whose fields `field` gives by name.
fn commanded<'f>(hooks: &str, field: impl Fn(&str) -> Option<&'f str>) -> Option<Vec<Interaction>> {
    let name = given(field("command"))?;
    Some(vec![Interaction::Command(Command {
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
    })])
}

/// What the press `payload` asks: each of its actions, in the order Slack
/// lists them, on the message its container names, all answered through the
/// one response URL. Slack lists them in an array, so none is passed over
/// as though the first were all. A payload of another type, such as a
/// dialog's, is read as [`Interaction::Other`]; one that is no JSON object,
/// or lists no action or one with no id, is none.
fn pressed(hooks: &str, payload: &str) -> Option<Vec<Interaction>> {
    let read = document(payload.as_bytes(), MOST_DELIVERY_BYTES)?;
    let root = read.root();
    if text_at(&root, "type") != Some(BLOCK_ACTIONS) {
        return Some(vec![Interaction::Other]);
    }
    let id = |name: &str| given(at(&root, name).and_then(|object| text_at(&object, "id")));
    let message = at(&root, "container").and_then(|container| text_at(&container, "message_ts"));
    let (place, user) = (id("channel")?, id("user")?);
    let reply = reply(hooks, text_at(&root, "response_url"))?;
    let context = context(id_of(id("team")), id_of(id("enterprise")));
    let presses = at(&root, "actions")?
        .children()
        .map(|action| {
            let value = text_at(&action, "value").or_else(|| {
                at(&action, "selected_option").and_then(|option| text_at(&option, "value"))
            });
            Some(Interaction::Press(Press {
                action: given(text_at(&action, "action_id"))?.to_owned(),
                value: value.map(ToOwned::to_owned),
                message: given(message).map(ToOwned::to_owned),
                place: place.to_owned(),
                user: user.to_owned(),
                reply: reply.clone(),
                context: context.clone(),
            }))
        })
        .collect::<Option<Vec<_>>>()?;
    (!presses.is_empty()).then_some(presses)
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

#[cfg(test)]
mod tests;
