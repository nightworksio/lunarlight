//! What Discord posts: an interaction, a ping, a command, a press of a
//! message's component or a member typing into an option that completes
//! (<https://discord.com/developers/docs/interactions/receiving-and-responding>).

use lunarlight_json::{Node, Step, Value};
use lunarlight_secret::Secret;

use super::{
    Command, Completing, Context, Interaction, MOST_DELIVERY_BYTES, Press, Reply, To, Valued,
    document, given, number,
};
use crate::answer::shaped;
use crate::history::{at, text_at};
use crate::vendor::Vendor;

/// Discord's ping, which an endpoint answers with a pong.
const PING: u64 = 1;
/// A slash command, or a command of a message's or a user's menu.
const APPLICATION_COMMAND: u64 = 2;
/// A press of a message's component: a button, or a choice of a menu.
const MESSAGE_COMPONENT: u64 = 3;
/// A member typing into an option that completes.
const AUTOCOMPLETE: u64 = 4;
/// An option holding a subcommand.
const SUB_COMMAND: u64 = 1;
/// An option holding a group of subcommands.
const SUB_COMMAND_GROUP: u64 = 2;
/// How deep subcommands go: a group, and a subcommand in it.
const MOST_SUBCOMMANDS: usize = 2;
/// What an interaction's token is called where it is held.
pub(super) const TOKEN: &str = "a Discord interaction's token";
/// The kinds of channel that are threads: an announcement channel's, a
/// public one and a private one
/// (<https://discord.com/developers/docs/resources/channel#channel-object-channel-types>).
const THREADS: [u64; 3] = [10, 11, 12];

/// What the interaction `body`, sent to `application`, asks. One of
/// another application, or of a kind that is not read, is
/// [`Interaction::Other`]. None where it is no interaction, or names no
/// id, channel or member.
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
    if ![APPLICATION_COMMAND, MESSAGE_COMPONENT, AUTOCOMPLETE].contains(&kind) {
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
    let context = context(&root)?;
    let reply = Reply {
        to: To::Discord {
            application: application.to_owned(),
            token: Secret::named(TOKEN, given(text_at(&root, "token"))?.to_owned()),
            interaction: context.interaction.clone()?,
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
            context,
        }));
    }
    let (name, options) = named(&data, given(text_at(&data, "name"))?.to_owned(), 0);
    if kind == AUTOCOMPLETE {
        // The option typed into is the one Discord says has the focus.
        let focus = options.iter().find(|option| {
            at(option, "focused").is_some_and(|focus| matches!(focus.value(), Value::Bool(true)))
        });
        let Some((focused, typed, takes)) = focus.and_then(|option| {
            Some((
                text_at(option, "name")?,
                scalar(&option.get(Step::Key("value"))?)?,
                Valued::of(option.get(Step::Key("type")).as_ref()),
            ))
        }) else {
            return Some(Interaction::Other);
        };
        return Some(Interaction::Completing(Completing {
            name,
            focused: focused.to_owned(),
            typed,
            takes,
            place,
            user,
            reply,
        }));
    }
    Some(Interaction::Command(Command {
        name: Some(name),
        text: String::new(),
        options: values(&options),
        place,
        user,
        reply,
        context,
        replies_to: None,
        thread: None,
        at: None,
    }))
}

/// What the interaction `root` names of where it was given and by whom:
/// its server, the channel the thread it was given in lies in, the roles
/// its member holds there, and its own id, which it is read only with.
/// None where it names no id.
fn context(root: &Node<'_>) -> Option<Context> {
    let snowflake = |id: Option<&str>| {
        id.filter(|id| shaped(Vendor::Discord, id))
            .map(ToOwned::to_owned)
    };
    let interaction = snowflake(text_at(root, "id"))?;
    let channel = at(root, "channel");
    let threaded = channel
        .as_ref()
        .and_then(|channel| number(channel, "type"))
        .is_some_and(|kind| THREADS.contains(&kind));
    let parent = channel
        .as_ref()
        .filter(|_| threaded)
        .and_then(|channel| snowflake(text_at(channel, "parent_id")));
    let workspace = snowflake(text_at(root, "guild_id"));
    // A member is named in a server alone, and holds its roles there.
    let roles = at(root, "member")
        .filter(|_| workspace.is_some())
        .map(|member| {
            at(&member, "roles")
                .map(|roles| {
                    roles
                        .children()
                        .filter_map(|role| snowflake(role.as_str()))
                        .collect()
                })
                .unwrap_or_default()
        });
    Some(Context {
        workspace,
        enterprise: None,
        parent,
        roles,
        member: None,
        interaction: Some(interaction),
    })
}

/// The command `node` names, after `name`, and the options it was given:
/// a subcommand, or a group and a subcommand in it, each named after a
/// space, and the options of the deepest.
fn named<'a>(node: &Node<'a>, mut name: String, depth: usize) -> (String, Vec<Node<'a>>) {
    let options: Vec<Node<'a>> = at(node, "options")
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
    (name, options)
}

/// The value of each of `options` that has one, by its name.
fn values(options: &[Node<'_>]) -> Vec<(String, String)> {
    options
        .iter()
        .filter_map(|option| {
            let called = text_at(option, "name")?;
            Some((called.to_owned(), scalar(&option.get(Step::Key("value"))?)?))
        })
        .collect()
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
