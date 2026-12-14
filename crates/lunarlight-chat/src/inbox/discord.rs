//! What Discord posts: an interaction, a ping, a command or a press of a
//! message's component
//! (<https://discord.com/developers/docs/interactions/receiving-and-responding>).

use lunarlight_json::{Node, Step, Value};
use lunarlight_secret::Secret;

use super::{Command, Interaction, MOST_DELIVERY_BYTES, Press, Reply, To, document, given, number};
use crate::answer::shaped;
use crate::history::{at, text_at};
use crate::vendor::Vendor;

/// Discord's ping, which an endpoint answers with a pong.
const PING: u64 = 1;
/// A slash command, or a command of a message's or a user's menu.
const APPLICATION_COMMAND: u64 = 2;
/// A press of a message's component: a button, or a choice of a menu.
const MESSAGE_COMPONENT: u64 = 3;
/// An option holding a subcommand.
const SUB_COMMAND: u64 = 1;
/// An option holding a group of subcommands.
const SUB_COMMAND_GROUP: u64 = 2;
/// How deep subcommands go: a group, and a subcommand in it.
const MOST_SUBCOMMANDS: usize = 2;
/// What an interaction's token is called where it is held.
pub(super) const TOKEN: &str = "a Discord interaction's token";

/// What the interaction `body`, sent to `application`, asks. One of
/// another application, or of a kind that is not read, is
/// [`Interaction::Other`]. None where it is no interaction, or names no
/// channel or member.
pub(super) fn read(application: &str, body: &[u8]) -> Option<Interaction> {
    let read = document(body, MOST_DELIVERY_BYTES)?;
    let root = read.root();
    let kind = number(&root, "type")?;
    if kind == PING {
        return Some(Interaction::Ping);
    }
    if text_at(&root, "application_id") != Some(application) {
        return Some(Interaction::Other);
    }
    if kind != APPLICATION_COMMAND && kind != MESSAGE_COMPONENT {
        return Some(Interaction::Other);
    }
    let data = at(&root, "data")?;
    let place = given(text_at(&root, "channel_id"))?.to_owned();
    let user = at(&root, "member")
        .and_then(|member| at(&member, "user"))
        .or_else(|| at(&root, "user"))
        .and_then(|user| text_at(&user, "id"))
        .filter(|user| shaped(Vendor::Discord, user))?
        .to_owned();
    let reply = Reply {
        to: To::Discord {
            application: application.to_owned(),
            token: Secret::named(TOKEN, given(text_at(&root, "token"))?.to_owned()),
        },
    };
    if kind == MESSAGE_COMPONENT {
        let value = at(&data, "values")
            .and_then(|values| values.children().next())
            .and_then(|value| value.as_str().map(ToOwned::to_owned));
        let message = at(&root, "message")
            .and_then(|message| text_at(&message, "id"))
            .filter(|id| shaped(Vendor::Discord, id));
        return Some(Interaction::Press(Press {
            action: given(text_at(&data, "custom_id"))?.to_owned(),
            value,
            message: message.map(ToOwned::to_owned),
            place,
            user,
            reply,
        }));
    }
    let (name, options) = named(&data, given(text_at(&data, "name"))?.to_owned(), 0);
    Some(Interaction::Command(Command {
        name: Some(name),
        text: String::new(),
        options,
        place,
        user,
        reply,
    }))
}

/// The command `node` names, after `name`, and the options it was given:
/// a subcommand, or a group and a subcommand in it, each named after a
/// space, and the options of the deepest.
fn named(node: &Node<'_>, mut name: String, depth: usize) -> (String, Vec<(String, String)>) {
    let options: Vec<Node<'_>> = at(node, "options")
        .map(|options| options.children().collect())
        .unwrap_or_default();
    if depth < MOST_SUBCOMMANDS
        && let Some(sub) = options.iter().find(|option| {
            matches!(
                number(option, "type"),
                Some(SUB_COMMAND | SUB_COMMAND_GROUP)
            )
        })
        && let Some(called) = given(text_at(sub, "name"))
    {
        name.push(' ');
        name.push_str(called);
        return named(sub, name, depth.saturating_add(1));
    }
    let values = options
        .iter()
        .filter_map(|option| {
            let called = text_at(option, "name")?;
            Some((called.to_owned(), scalar(&option.get(Step::Key("value"))?)?))
        })
        .collect();
    (name, values)
}

/// The value `node`, as text: a string as it reads, a number or a boolean
/// as JSON writes it.
fn scalar(node: &Node<'_>) -> Option<String> {
    match node.value() {
        Value::String(text) | Value::Number(text) => Some(text.to_owned()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}
