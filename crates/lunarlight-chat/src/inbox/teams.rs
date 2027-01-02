//! What Teams posts to a bot: an activity, taken only where the token the
//! Bot Framework vouched for it with names the service URL the activity
//! does, on the bot's service origin, so that an answer carrying the bot's
//! token goes there alone
//! (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication>,
//! "Step 4"). A message to the bot is a command, and a press of a card's
//! `Action.Execute` a press
//! (<https://learn.microsoft.com/en-us/adaptive-cards/authoring-cards/universal-action-model>).
//! Each names the tenant and the member's Microsoft Entra object id where
//! the activity does: its `channelData.tenant.id` and its sender's
//! `aadObjectId`
//! (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/build-conversational-capability>,
//! "Teams channel data"), and each the activity's own `id`, by which one the
//! Bot Connector sends again is told from a new one.

use lunarlight_json::Node;

use super::{
    Command, Context, Interaction, MOST_DELIVERY_BYTES, Press, Reply, TEAMS_CHANNEL, To, document,
    given, id_of, under,
};
use crate::error::{Error, Kind};
use crate::history::{at, optional_list_at, text_at};
use crate::target::TEAMS_THREAD;
use crate::vendor::Vendor;

/// The type of an activity that carries a member's message.
const MESSAGE: &str = "message";
/// The type of an activity that asks the bot for an answer at once.
const INVOKE: &str = "invoke";
/// The name of the invoke a card's `Action.Execute` makes.
const CARD_ACTION: &str = "adaptiveCard/action";
/// The type of the action a press of a card's button names.
const EXECUTE: &str = "Action.Execute";
/// The trigger of an action a member pressed, where the invoke names one.
const MANUAL: &str = "manual";
/// The type of an entity that mentions an account.
const MENTION: &str = "mention";
/// The most mentions of the bot, each told once, a message is read for.
/// Each is one pass over the text, and the body's own bound leaves room
/// for thousands; Teams caps a message near 28 KB, which holds a handful.
const MOST_MENTIONS: usize = 16;
/// The type of a conversation between a member and the bot alone, where a
/// message is to the bot without naming it.
const PERSONAL: &str = "personal";

/// What the activity `body` asks, where its token vouched for the service
/// URL `vouched` and the activity names the same, on `origin`. An activity
/// of another type, a message that is not to the bot, or one the bot sent,
/// is [`Interaction::Other`]; an activity that is no JSON object is
/// unread, whatever its token vouched for.
pub(super) fn read(origin: &str, vouched: Option<&str>, body: &[u8]) -> Result<Interaction, Error> {
    let unvouched = || Error::of(Kind::Unvouched, Vendor::Teams);
    let unread = || Error::of(Kind::Unread, Vendor::Teams);
    let read = document(body, MOST_DELIVERY_BYTES).ok_or_else(unread)?;
    let root = read.root();
    let named = text_at(&root, "serviceUrl");
    if named.is_none() || named != vouched {
        return Err(unvouched());
    }
    let service = named
        .filter(|service| under(service, origin).is_some())
        .ok_or_else(unvouched)?
        .trim_end_matches('/');
    if text_at(&root, "channelId") != Some(TEAMS_CHANNEL) {
        return Err(unread());
    }
    let conversation = at(&root, "conversation").ok_or_else(unread)?;
    let place = given(text_at(&conversation, "id")).ok_or_else(unread)?;
    let id = given(text_at(&root, "id")).ok_or_else(unread)?;
    let account = |name: &str| given(at(&root, name).and_then(|account| text_at(&account, "id")));
    let bot = account("recipient").ok_or_else(unread)?;
    let user = account("from").ok_or_else(unread)?;
    if user == bot {
        return Ok(Interaction::Other);
    }
    let context = || Context {
        workspace: id_of(
            at(&root, "channelData")
                .and_then(|data| at(&data, "tenant"))
                .and_then(|tenant| text_at(&tenant, "id")),
        ),
        parent: place
            .split_once(TEAMS_THREAD)
            .and_then(|(channel, _)| given(Some(channel)))
            .map(ToOwned::to_owned),
        member: id_of(at(&root, "from").and_then(|from| text_at(&from, "aadObjectId"))),
        activity: Some(id.to_owned()),
        ..Context::default()
    };
    let reply = |activity: &str| Reply {
        to: To::Teams {
            service: service.to_owned(),
            conversation: place.to_owned(),
            activity: activity.to_owned(),
        },
    };
    match text_at(&root, "type") {
        Some(MESSAGE) => {
            let personal = text_at(&conversation, "conversationType") == Some(PERSONAL);
            let Some(text) = spoken(&root, bot, personal) else {
                return Ok(Interaction::Other);
            };
            Ok(Interaction::Command(Command {
                name: None,
                text,
                options: Vec::new(),
                place: place.to_owned(),
                user: user.to_owned(),
                reply: reply(id),
                context: context(),
                replies_to: None,
                thread: None,
                at: None,
            }))
        }
        Some(INVOKE) if text_at(&root, "name") == Some(CARD_ACTION) => {
            let Some(action) = executed(&root) else {
                return Ok(Interaction::Other);
            };
            let Some(verb) = given(text_at(&action, "verb")) else {
                return Ok(Interaction::Other);
            };
            let message = given(text_at(&root, "replyToId"));
            Ok(Interaction::Press(Press {
                action: verb.to_owned(),
                value: at(&action, "data").map(|data| data.raw().to_owned()),
                message: message.map(ToOwned::to_owned),
                place: place.to_owned(),
                user: user.to_owned(),
                reply: reply(message.unwrap_or(id)),
                context: context(),
            }))
        }
        _ => Ok(Interaction::Other),
    }
}

/// The text of the message `root`, as a command speaks it to `bot`: every
/// mention of the bot left out, where it mentions the bot or is given in a
/// conversation with the bot alone. Entities written as no list are not
/// read as no mention, which would leave a mention in what is spoken.
fn spoken(root: &Node<'_>, bot: &str, personal: bool) -> Option<String> {
    let text = text_at(root, "text")?;
    let entities = optional_list_at(root, "entities")?;
    let named = entities
        .iter()
        .filter(|entity| text_at(entity, "type") == Some(MENTION))
        .filter(|entity| {
            at(entity, "mentioned").and_then(|mentioned| text_at(&mentioned, "id")) == Some(bot)
        })
        .filter_map(|entity| text_at(entity, "text"))
        .filter(|mention| !mention.is_empty());
    let mut told: Vec<&str> = Vec::new();
    for mention in named {
        if told.len() == MOST_MENTIONS {
            break;
        }
        if !told.contains(&mention) {
            told.push(mention);
        }
    }
    told.retain(|mention| text.contains(mention));
    if told.is_empty() && !personal {
        return None;
    }
    let spoken = told.into_iter().fold(text.to_owned(), |spoken, mention| {
        spoken.replace(mention, " ")
    });
    Some(spoken.trim().to_owned())
}

/// The action of a card's button a member pressed, where the invoke
/// `root` is one: an `Action.Execute`, triggered by hand.
fn executed<'a>(root: &Node<'a>) -> Option<Node<'a>> {
    let value = at(root, "value")?;
    if text_at(&value, "trigger").is_some_and(|trigger| trigger != MANUAL) {
        return None;
    }
    at(&value, "action").filter(|action| text_at(action, "type") == Some(EXECUTE))
}
