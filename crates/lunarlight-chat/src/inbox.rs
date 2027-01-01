//! What a chat service sends in: the commands members give a bot and the
//! buttons they press, each read only once `lunarlight-webhook` has
//! vouched for the delivery that carried it, and the answer each takes.
//!
//! A delivery is checked first and read after, so that nothing a forged
//! one says is ever believed: [`Inbox::read`] takes the
//! [`Verified`] that `lunarlight_webhook::verify` answered under the
//! scheme [`Inbox::scheme`] names, for the very body it reads and, where
//! the inbox is [`keyed`](Inbox::keyed), with its own key, or, from a Teams
//! bot, the token
//! [`Inbox::check_token`] checked with the keys [`Inbox::endorsed`] keeps. What
//! it reads is the same for every service: a [`Command`] or a [`Press`],
//! where it was given and by whom, and the [`Reply`] its answer goes
//! through, which [`Target::answer`](crate::Target::answer) writes.

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, JwkSet, Verifier};
use lunarlight_gateway::discord::Dispatch;
use lunarlight_http::Headers;
use lunarlight_http::base::origin_of;
use lunarlight_json::{Document, Limits, New, Options, parse_object};
use lunarlight_openid::{IdToken, Rules};
use lunarlight_secret::Secret;
use lunarlight_webhook::openid::{BOT_FRAMEWORK_LEEWAY, BotFramework, SERVICE_URL, bearer};
use lunarlight_webhook::{Refused, Scheme, Verified, vendors};

use crate::bot::Cloud;
use crate::error::{Error, Kind};
pub(crate) use crate::members::number;
use crate::vendor::Vendor;

mod at_once;
mod callback;
mod discord;
mod joined;
mod matrix;
mod press;
mod reply;
mod slack;
mod sync;
mod teams;
mod written;

use callback::Valued;
pub use callback::{Callback, Completing, MOST_CHOICE_CHARS, MOST_CHOICES};
pub use joined::MOST_JOINED_BYTES;
pub use press::Pressing;
pub use reply::MOST_SLACK_ANSWERS;
pub use sync::{
    MOST_SYNC_BYTES, MOST_SYNC_MESSAGES, MOST_SYNC_WAIT_MS, SYNC_MESSAGES, Synced, Syncing,
};

/// The most bytes of a delivery that is read: a Slack press carries the
/// whole message its button is on, blocks and all, and a Matrix
/// transaction many events, each well within this.
pub const MOST_DELIVERY_BYTES: usize = 1024 * 1024;
/// The most bytes of a Matrix command's prefix.
pub const MOST_PREFIX_BYTES: usize = 64;
/// Where Slack's response URLs lie: an answer goes to one there alone.
pub const SLACK_HOOKS: &str = "https://hooks.slack.com";
/// The channel id of Microsoft Teams, as its activities name it: a key that
/// signs a Teams bot's token is endorsed for it, and each activity names it
/// (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication>,
/// "Step 3" and "Step 4").
pub const TEAMS_CHANNEL: &str = "msteams";

/// How deep a delivery is read: a Slack press nests the blocks of its
/// message, and nothing read is deeper than five objects below the top.
const MOST_DELIVERY_DEPTH: usize = 64;
/// The type of an invoke's answer that Teams shows the presser as a
/// message
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/universal-actions-for-adaptive-cards/overview>).
const TEAMS_SHOWN: &str = "application/vnd.microsoft.activity.message";
/// The type of an invoke's answer that tells Teams the press was refused,
/// with a code and a message of the app's
/// (<https://learn.microsoft.com/en-us/adaptive-cards/authoring-cards/universal-action-model>,
/// "Response format").
const TEAMS_REFUSED: &str = "application/vnd.microsoft.error";
/// Discord's answer to a ping.
const DISCORD_PONG: u8 = 1;
/// Discord's answer that says the app is working, to be edited once it has
/// worked: a message the asker sees "thinking" until then.
const DISCORD_DEFERRED: u8 = 5;
/// The name of the Gateway event that carries a Discord interaction
/// (<https://discord.com/developers/docs/events/gateway-events#interaction-create>).
const INTERACTION_CREATE: &str = "INTERACTION_CREATE";
/// The flag of a Discord message the asker alone sees.
const DISCORD_EPHEMERAL: u8 = 64;

/// Who sees an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Seen {
    /// The member who asked alone, where the service shows an answer to
    /// one member: Slack and Discord do; Matrix and Teams show it to the
    /// room or the conversation.
    #[default]
    Asker,
    /// Everyone where it was asked.
    Everyone,
}

/// What vouches for a delivery: the [`Verified`] that
/// `lunarlight_webhook::verify` answered, or the token of a Teams bot's
/// delivery that [`Inbox::check_token`] checked.
#[derive(Debug, Clone, Copy)]
pub enum Vouched<'a> {
    /// A delivery verified under its service's scheme.
    Delivery(&'a Verified),
    /// A Teams bot's delivery, vouched for by the bearer token the Bot
    /// Framework issued, checked under its rules.
    Bot(&'a IdToken),
}

/// Where an answer goes: a Slack command's response URL, a Discord
/// interaction's own webhook, the Matrix message that gave the command, or
/// the Teams activity. The URL and the token in it are credentials, and
/// its `Debug` shows neither. Two are equal where an answer to each goes to
/// one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub(crate) to: To,
}

/// Where an answer goes, by service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum To {
    /// A Slack response URL, open for thirty minutes and five answers.
    Slack {
        /// The URL, which carries its own token.
        url: Secret<String>,
    },
    /// A Discord interaction's webhook, open for fifteen minutes.
    Discord {
        /// The application's id.
        application: String,
        /// The interaction's token.
        token: Secret<String>,
        /// The interaction's id, which its callback names.
        interaction: String,
    },
    /// A Matrix room, in reply to the message that gave the command.
    Matrix {
        /// The room.
        room: String,
        /// The message.
        event: String,
        /// The thread it was given in, by the message it started under.
        thread: Option<String>,
    },
    /// A Teams conversation, in reply to an activity, through the service
    /// the activity's token vouched for.
    Teams {
        /// The service's URL, with no `/` at its end.
        service: String,
        /// The conversation.
        conversation: String,
        /// The activity answered.
        activity: String,
    },
}

impl Reply {
    /// The service the answer goes to.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        match self.to {
            To::Slack { .. } => Vendor::Slack,
            To::Discord { .. } => Vendor::Discord,
            To::Matrix { .. } => Vendor::Matrix,
            To::Teams { .. } => Vendor::Teams,
        }
    }

    /// The Bot Framework's service a Teams answer goes through, where it
    /// is a Teams reply: the one
    /// [`Target::teams_bot`](crate::Target::teams_bot) is given to answer
    /// it.
    #[must_use]
    pub fn service(&self) -> Option<&str> {
        match &self.to {
            To::Teams { service, .. } => Some(service),
            _ => None,
        }
    }
}

/// Where an interaction was given past its place, and who gave it past
/// their id, as each service names them; read alike for a command and a
/// press, each where the service names it and none where it does not.
#[derive(Debug, Clone, Default)]
pub(crate) struct Context {
    /// Slack's team, Discord's server, Teams' tenant.
    pub(crate) workspace: Option<String>,
    /// Slack's Enterprise Grid organization.
    pub(crate) enterprise: Option<String>,
    /// The channel the thread it was given in lies in.
    pub(crate) parent: Option<String>,
    /// The roles a Discord member holds in the server.
    pub(crate) roles: Option<Vec<String>>,
    /// The member's Microsoft Entra object id, from Teams.
    pub(crate) member: Option<String>,
    /// Discord's id of the interaction.
    pub(crate) interaction: Option<String>,
    /// Teams' id of the activity.
    pub(crate) activity: Option<String>,
}

/// A command a member gave.
#[derive(Debug, Clone)]
pub struct Command {
    pub(crate) name: Option<String>,
    pub(crate) text: String,
    pub(crate) options: Vec<(String, String)>,
    pub(crate) place: String,
    pub(crate) user: String,
    pub(crate) reply: Reply,
    pub(crate) context: Context,
    pub(crate) replies_to: Option<String>,
    pub(crate) thread: Option<String>,
    pub(crate) at: Option<Timestamp>,
}

impl Command {
    /// The command, as the service names it: Slack's slash command with
    /// its `/`, Discord's command with its subcommands after it, each
    /// after a space, a Matrix command's prefix. A message to a Teams bot
    /// is a command of its own, and names none.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// What was written after it: Slack's text, the rest of a Matrix
    /// message, a Teams message with every mention of the bot left out,
    /// each with the white space at its ends trimmed. Discord gives
    /// [`options`](Self::options) in its place.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The options a Discord command was given, each by its name, a value
    /// that is not text written as JSON writes it.
    #[must_use]
    pub fn options(&self) -> &[(String, String)] {
        &self.options
    }

    /// The option `name` of a Discord command, where it was given.
    #[must_use]
    pub fn option(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(given, _)| given == name)
            .map(|(_, value)| value.as_str())
    }

    /// The channel, the room or the conversation it was given in.
    #[must_use]
    pub fn place(&self) -> &str {
        &self.place
    }

    /// The member who gave it, by the service's id for them.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// Where its answer goes.
    #[must_use]
    pub const fn reply(&self) -> &Reply {
        &self.reply
    }

    /// The workspace it was given in: Slack's team, Discord's server,
    /// where it was given in one, or the Microsoft Entra tenant Teams
    /// names. An application that answers several tells their members
    /// apart by it, as a member's id is unique within one alone.
    #[must_use]
    pub fn workspace(&self) -> Option<&str> {
        self.context.workspace.as_deref()
    }

    /// The Enterprise Grid organization a Slack workspace is of, where it
    /// is of one.
    #[must_use]
    pub fn enterprise(&self) -> Option<&str> {
        self.context.enterprise.as_deref()
    }

    /// The channel the thread it was given in lies in: a Discord thread's
    /// parent channel, or the Teams channel a conversation's thread is of,
    /// so that a permission granted for the channel holds in its threads.
    #[must_use]
    pub fn parent(&self) -> Option<&str> {
        self.context.parent.as_deref()
    }

    /// The roles the Discord member who gave it holds in the server, by
    /// their ids, where it was given in one.
    #[must_use]
    pub fn roles(&self) -> Option<&[String]> {
        self.context.roles.as_deref()
    }

    /// The Microsoft Entra object id of the Teams member who gave it, as
    /// Teams gives it: the one id of theirs that holds across the bot's
    /// conversations and the tenant's directory.
    #[must_use]
    pub fn member(&self) -> Option<&str> {
        self.context.member.as_deref()
    }

    /// Discord's id of the interaction, which a callback through
    /// [`Target::callback`](crate::Target::callback) names.
    #[must_use]
    pub fn interaction(&self) -> Option<&str> {
        self.context.interaction.as_deref()
    }

    /// Teams' own id of the activity, on a press too, whose reply goes to
    /// the message its card is on. The Bot Connector sends an activity
    /// again under the id it had, so a caller that keeps the ids it has
    /// read tells one sent again from a new one. It tells no replay: the
    /// token vouches for no body, so whoever has one writes any id.
    #[must_use]
    pub fn activity(&self) -> Option<&str> {
        self.context.activity.as_deref()
    }

    /// The Matrix message the command replies to, where it truly replies
    /// to one: a message in a thread that falls back to a reply to the
    /// thread's latest, for a client that shows no threads, replies to
    /// none.
    #[must_use]
    pub fn replies_to(&self) -> Option<&str> {
        self.replies_to.as_deref()
    }

    /// The Matrix thread the command was given in, by the message it
    /// started under.
    #[must_use]
    pub fn thread(&self) -> Option<&str> {
        self.thread.as_deref()
    }

    /// When the homeserver received a Matrix command, as its
    /// `origin_server_ts` says: a command given while nothing listened is
    /// told apart by it.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        self.at
    }
}

/// A button a member pressed.
#[derive(Debug, Clone)]
pub struct Press {
    pub(crate) action: String,
    pub(crate) value: Option<String>,
    pub(crate) message: Option<String>,
    pub(crate) place: String,
    pub(crate) user: String,
    pub(crate) reply: Reply,
    pub(crate) context: Context,
}

impl Press {
    /// What the button says it does, as the app named it: Slack's
    /// `action_id`, Discord's `custom_id`, the `verb` of a Teams card's
    /// `Action.Execute`.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// What the button carries beside it: a Slack button's `value` or the
    /// option chosen of a menu, a Discord menu's first choice, a Teams
    /// action's `data` as the JSON it was written in.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// The message the button is on, where the service names it.
    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The channel or the conversation it was pressed in.
    #[must_use]
    pub fn place(&self) -> &str {
        &self.place
    }

    /// The member who pressed it, by the service's id for them.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// Where its answer goes.
    #[must_use]
    pub const fn reply(&self) -> &Reply {
        &self.reply
    }

    /// The workspace it was pressed in, as
    /// [`Command::workspace`] names one.
    #[must_use]
    pub fn workspace(&self) -> Option<&str> {
        self.context.workspace.as_deref()
    }

    /// The Enterprise Grid organization a Slack workspace is of, where it
    /// is of one.
    #[must_use]
    pub fn enterprise(&self) -> Option<&str> {
        self.context.enterprise.as_deref()
    }

    /// The channel the thread it was pressed in lies in, as
    /// [`Command::parent`] names one.
    #[must_use]
    pub fn parent(&self) -> Option<&str> {
        self.context.parent.as_deref()
    }

    /// The roles the Discord member who pressed it holds in the server, by
    /// their ids, where it was pressed in one.
    #[must_use]
    pub fn roles(&self) -> Option<&[String]> {
        self.context.roles.as_deref()
    }

    /// The Microsoft Entra object id of the Teams member who pressed it,
    /// as Teams gives it.
    #[must_use]
    pub fn member(&self) -> Option<&str> {
        self.context.member.as_deref()
    }

    /// Discord's id of the interaction, which a callback through
    /// [`Target::callback`](crate::Target::callback) names.
    #[must_use]
    pub fn interaction(&self) -> Option<&str> {
        self.context.interaction.as_deref()
    }

    /// Teams' own id of the activity, on a press too, whose reply goes to
    /// the message its card is on. The Bot Connector sends an activity
    /// again under the id it had, so a caller that keeps the ids it has
    /// read tells one sent again from a new one. It tells no replay: the
    /// token vouches for no body, so whoever has one writes any id.
    #[must_use]
    pub fn activity(&self) -> Option<&str> {
        self.context.activity.as_deref()
    }
}

/// What a delivery asks.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Interaction {
    /// The service checking the endpoint answers: Discord's ping, Slack's
    /// check of its certificate.
    Ping,
    /// A command.
    Command(Command),
    /// A press of a button.
    Press(Press),
    /// A Discord member typing into an option that completes, answered at
    /// once with its choices.
    Completing(Completing),
    /// Something else the service sends, which is answered and not read:
    /// another app's interaction, a Teams activity that is not a message
    /// to the bot.
    Other,
}

/// How a service sends in, and what is kept of it to read a delivery.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Taking {
    /// Slack's commands and presses, with where its response URLs lie.
    Slack { hooks: String },
    /// A Discord application's interactions.
    Discord { application: String },
    /// The Matrix messages pushed to an application service, those that
    /// start with `prefix`, from anyone but `own`.
    Matrix { prefix: String, own: matrix::Own },
    /// The activities Teams posts to the bot `app`, of the cloud `cloud`,
    /// through a service at `origin`, their tokens from `issuer` where one
    /// is named in place of the cloud's own.
    Teams {
        app: String,
        cloud: Cloud,
        issuer: Option<String>,
        origin: String,
    },
}

/// Where a service's commands and presses are taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbox {
    taking: Taking,
    /// The id of the key a delivery is verified with, where the inbox is
    /// held to one.
    key: Option<String>,
}

impl Inbox {
    /// Slack's slash commands and button presses, as Slack posts them
    /// signed with the app's signing secret, each answered through a
    /// response URL under [`SLACK_HOOKS`].
    #[must_use]
    pub fn slack() -> Self {
        Self {
            taking: Taking::Slack {
                hooks: SLACK_HOOKS.to_owned(),
            },
            key: None,
        }
    }

    /// The interactions Discord posts to the application `application`,
    /// signed with its public key. One of another application is read as
    /// [`Interaction::Other`].
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `application` is not written as Discord
    /// writes an id.
    pub fn discord(application: &str) -> Result<Self, Error> {
        if !crate::answer::shaped(Vendor::Discord, application) {
            return Err(Error::of(Kind::BadId, Vendor::Discord));
        }
        Ok(Self {
            taking: Taking::Discord {
                application: application.to_owned(),
            },
            key: None,
        })
    }

    /// The messages a homeserver pushes to an application service that
    /// begin with the word `prefix`, such as `!deploy`, from anyone but the
    /// service's own user `own`, so that it never answers itself.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCommand`] where `prefix` is empty, longer than
    /// [`MOST_PREFIX_BYTES`] or holds white space or a control character;
    /// [`Kind::BadId`] where `own` is not a Matrix user id.
    pub fn matrix(prefix: &str, own: &str) -> Result<Self, Error> {
        let inbox = Self::matrix_of(prefix, matrix::Own::Id(own.to_owned()))?;
        if !user_id(own) {
            return Err(Error::of(Kind::BadId, Vendor::Matrix));
        }
        Ok(inbox)
    }

    /// The Matrix messages that begin with the word `prefix`, from anyone
    /// but `own`.
    fn matrix_of(prefix: &str, own: matrix::Own) -> Result<Self, Error> {
        let word = (1..=MOST_PREFIX_BYTES).contains(&prefix.len())
            && !prefix
                .chars()
                .any(|letter| letter.is_whitespace() || letter.is_control());
        if !word {
            return Err(Error::of(Kind::BadCommand, Vendor::Matrix));
        }
        let prefix = prefix.to_owned();
        Ok(Self {
            taking: Taking::Matrix { prefix, own },
            key: None,
        })
    }

    /// The activities Teams posts to the bot `app_id` of `cloud`, each with
    /// a token the Bot Framework signs, taken where the service it names
    /// lies on the origin of the cloud's [`service`](Cloud::service).
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `app_id` is empty or holds a byte that is not
    /// printable ASCII.
    pub fn teams(app_id: &str, cloud: Cloud) -> Result<Self, Error> {
        if app_id.is_empty() || !app_id.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(Error::of(Kind::BadId, Vendor::Teams));
        }
        Ok(Self {
            taking: Taking::Teams {
                app: app_id.to_owned(),
                cloud,
                issuer: None,
                origin: origin_of(cloud.service())
                    .ok_or_else(|| Error::of(Kind::BadUrl, Vendor::Teams))?,
            },
            key: None,
        })
    }

    /// The same, with Slack's response URLs, or the Teams services an
    /// activity may name, at `base` in place of Slack's or the cloud's own:
    /// for a proxy, or a test's server.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not `https`, or plain `http` to
    /// this machine, or has a login, a query or a fragment;
    /// [`Kind::Unsupported`] for Discord and Matrix, whose deliveries name
    /// no URL an answer goes to.
    pub fn at(self, base: &str) -> Result<Self, Error> {
        let vendor = self.vendor();
        let base = crate::target::base(base, vendor)?;
        let taking = match self.taking {
            Taking::Slack { .. } => Taking::Slack { hooks: base },
            Taking::Teams {
                app, cloud, issuer, ..
            } => Taking::Teams {
                app,
                cloud,
                issuer,
                origin: origin_of(&base).ok_or_else(|| Error::of(Kind::BadUrl, vendor))?,
            },
            Taking::Discord { .. } | Taking::Matrix { .. } => {
                return Err(Error::of(Kind::Unsupported, vendor));
            }
        };
        Ok(Self {
            taking,
            key: self.key,
        })
    }

    /// The same Teams inbox, believing a token that names `issuer` as who
    /// issued it, in place of the cloud's own
    /// [`issuer`](BotFramework::issuer), whose tokens it then refuses: for a
    /// service that stands in for the Bot Connector and signs for itself,
    /// such as a relay or a test's server.
    ///
    /// **Who issues a token is what the inbox believes a delivery for.**
    /// Whoever holds a key of the set the caller then hands
    /// [`endorsed`](Self::endorsed) and names this issuer sends the bot any
    /// command and any press, as any member of any tenant. So the issuer is
    /// the operator's to name and never a request's, and the key set is the
    /// one that issuer publishes, fetched from an address the operator names
    /// too: with Microsoft's own set, no token of another issuer is taken.
    ///
    /// Nothing else is looser. The name is compared as it is written, with no
    /// case folded and no `/` at its end passed over; and a token is still
    /// signed with RS256 by a key endorsed for Teams, issued for this bot
    /// alone, held to its times, and vouches for the service the activity
    /// names, on the cloud's origin or the one [`at`](Self::at) names.
    ///
    /// ```
    /// use lunarlight_chat::{Cloud, Inbox};
    ///
    /// let inbox = Inbox::teams("b07f0000-1111-2222-3333-444455556666", Cloud::Public)?
    ///     .issued_by("https://relay.example.org")?
    ///     .at("https://relay.example.org/teams")?;
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `issuer` is empty or holds anything but
    /// printable ASCII; [`Kind::Unsupported`] for every service but Teams,
    /// whose deliveries carry no token an issuer names itself in.
    pub fn issued_by(self, issuer: &str) -> Result<Self, Error> {
        let vendor = self.vendor();
        let Taking::Teams {
            app, cloud, origin, ..
        } = self.taking
        else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        if issuer.is_empty() || !issuer.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        Ok(Self {
            taking: Taking::Teams {
                app,
                cloud,
                issuer: Some(issuer.to_owned()),
                origin,
            },
            key: self.key,
        })
    }

    /// The same, reading only a delivery verified with the key whose id is
    /// `id`, as `lunarlight-webhook`'s `Key::with_id` names it and
    /// [`Verified::key`] tells: for an application that takes one service's
    /// deliveries for several of its accounts, two Slack apps or two
    /// homeservers, each with a key of its own. The scheme is the same for
    /// both, and nothing else holds one's delivery away from the other's
    /// inbox.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for Teams, whose deliveries carry a token the
    /// inbox holds to its own bot.
    pub fn keyed(self, id: &str) -> Result<Self, Error> {
        if let Taking::Teams { .. } = self.taking {
            return Err(Error::of(Kind::Unsupported, Vendor::Teams));
        }
        Ok(Self {
            key: Some(id.to_owned()),
            ..self
        })
    }

    /// The service it takes deliveries of.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        match self.taking {
            Taking::Slack { .. } => Vendor::Slack,
            Taking::Discord { .. } => Vendor::Discord,
            Taking::Matrix { .. } => Vendor::Matrix,
            Taking::Teams { .. } => Vendor::Teams,
        }
    }

    /// The scheme `lunarlight_webhook::verify` checks a delivery under,
    /// with the app's signing secret, the application's public key or the
    /// homeserver's token. A Teams bot's deliveries carry a token, which
    /// [`check_token`](Self::check_token) checks, and have none.
    #[must_use]
    pub const fn scheme(&self) -> Option<Scheme<'static>> {
        match self.taking {
            Taking::Slack { .. } => Some(vendors::SLACK),
            Taking::Discord { .. } => Some(vendors::DISCORD),
            Taking::Matrix { .. } => Some(vendors::MATRIX_APPSERVICE),
            Taking::Teams { .. } => None,
        }
    }

    /// The token a Teams bot's delivery `headers` carries, checked as
    /// `lunarlight-webhook`'s [`BotFramework::verify`] checks one for the
    /// bot, of its cloud's [`bot_framework`](Cloud::bot_framework): the
    /// bearer token of its one `Authorization`, the delivery's missing,
    /// repeated and malformed refused there. Where the inbox names an issuer
    /// of its own ([`issued_by`](Self::issued_by)), it is held to that one in
    /// place of the cloud's, and to all else alike. It is checked with `keys`,
    /// those of the key set the framework's
    /// [`metadata`](BotFramework::metadata) document names that
    /// [`endorsed`](Self::endorsed) keeps, as `verifier` checks a
    /// signature, at the time `clock` tells. What it answers is what
    /// [`read`](Self::read) takes as [`Vouched::Bot`].
    ///
    /// Nothing for every other service, which signs its deliveries under
    /// its [`scheme`](Self::scheme).
    ///
    /// # Errors
    ///
    /// The future answers why the delivery is refused, as
    /// [`BotFramework::verify`] does.
    #[must_use]
    pub fn check_token(
        &self,
        verifier: &impl Verifier,
        headers: &Headers,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> Option<impl Future<Output = Result<IdToken, Refused>> + Send> {
        let Taking::Teams {
            app, cloud, issuer, ..
        } = &self.taking
        else {
            return None;
        };
        let rules = ruled(app, *cloud, issuer.as_deref());
        Some(checked(rules, verifier, headers, keys, clock))
    }

    /// The keys of the Bot Framework's key set `keys` that are endorsed for
    /// Teams, [`TEAMS_CHANNEL`], as [`BotFramework::endorsed`] keeps them:
    /// a token signed with a key endorsed only for another channel is not
    /// taken from Teams.
    ///
    /// # Errors
    ///
    /// [`Kind::Unread`] where `keys` is not a key set `lunarlight-crypto`
    /// reads within its limits; [`Kind::Unsupported`] for every service
    /// but Teams.
    pub fn endorsed(&self, keys: &[u8]) -> Result<JwkSet, Error> {
        let vendor = self.vendor();
        if vendor != Vendor::Teams {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        BotFramework::endorsed(keys, TEAMS_CHANNEL).map_err(|_| Error::of(Kind::Unread, vendor))
    }

    /// What the delivery `body` asks, `vouched` for as its service vouches
    /// for one: a delivery verified under the [`scheme`](Self::scheme), as
    /// [`Verified::scheme`] names it, over this very body, as
    /// [`Verified::vouches_for`] tells, and with the inbox's own key where
    /// it is [`keyed`](Self::keyed); or a Teams activity's token that
    /// [`check_token`](Self::check_token) checked, issued by the inbox's
    /// cloud for its bot, whose `serviceurl` claim names the service the
    /// activity does.
    ///
    /// Discord and Teams send one in each delivery, and Slack one command
    /// or each action of a press; a Matrix transaction carries the commands
    /// of many events, and none where it carries no command. A Discord
    /// interaction the bot's own Gateway session received is read by
    /// [`read_dispatch`](Self::read_dispatch), and what a Slack app's own
    /// Socket Mode session received by
    /// [`read_envelope`](Self::read_envelope).
    ///
    /// # Errors
    ///
    /// [`Kind::Unvouched`] where `vouched` is not for this service and this
    /// body: a delivery verified under another scheme, over another body or
    /// with another key than the inbox is keyed to, a token for a service other
    /// than Teams, one another issuer issued or one for another bot, or one
    /// that vouches for another service URL than the activity names, or
    /// one off the service's origin; [`Kind::Unread`]
    /// where the body is longer than [`MOST_DELIVERY_BYTES`], is not what
    /// the service sends in, or names no place or member, or a Slack
    /// response URL that is not Slack's.
    pub fn read(&self, vouched: Vouched<'_>, body: &[u8]) -> Result<Vec<Interaction>, Error> {
        let vendor = self.vendor();
        let unvouched = || Error::of(Kind::Unvouched, vendor);
        let unread = || Error::of(Kind::Unread, vendor);
        match (&self.taking, vouched) {
            (Taking::Slack { hooks }, Vouched::Delivery(verified)) => {
                if !self.vouched(verified, &vendors::SLACK, body) {
                    return Err(unvouched());
                }
                slack::read(hooks, body).ok_or_else(unread)
            }
            (Taking::Discord { application }, Vouched::Delivery(verified)) => {
                if !self.vouched(verified, &vendors::DISCORD, body) {
                    return Err(unvouched());
                }
                discord::read(application, body)
                    .map(|read| vec![read])
                    .ok_or_else(unread)
            }
            (Taking::Matrix { prefix, own }, Vouched::Delivery(verified)) => {
                if !self.vouched(verified, &vendors::MATRIX_APPSERVICE, body) {
                    return Err(unvouched());
                }
                matrix::read(prefix, own, body).ok_or_else(unread)
            }
            (
                Taking::Teams {
                    app,
                    cloud,
                    issuer,
                    origin,
                },
                Vouched::Bot(token),
            ) => {
                // A token checked under other rules, another cloud's or
                // another bot's, vouches for no activity of this one.
                let audience = token.claim("aud");
                let own = cloud.bot_framework().issuer();
                if token.issuer() != issuer.as_deref().unwrap_or(own)
                    || audience.as_deref() != Some(app.as_str())
                {
                    return Err(unvouched());
                }
                let vouched = token.claim(SERVICE_URL);
                teams::read(origin, vouched.as_deref(), body).map(|read| vec![read])
            }
            _ => Err(unvouched()),
        }
    }

    /// What a Discord `INTERACTION_CREATE` asks, which the bot's own
    /// Gateway session received: `dispatch`, as `lunarlight-gateway`'s
    /// session handed it over. The session its token opened vouches for
    /// it, so it is read with no signature. A [`Dispatch`] is made by
    /// nothing but a session reading a frame of its own connection, so no
    /// name and data from elsewhere can be passed off as one; and a body
    /// posted to an endpoint, which Discord signs, is read by
    /// [`read`](Self::read) alone, so that no unsigned post is ever taken
    /// for a dispatch.
    ///
    /// An interaction of another application, or of a kind that is not
    /// read, is [`Interaction::Other`], as one posted is: a session may
    /// be handed what is not the inbox's own, and that is no fault of the
    /// connection.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Discord;
    /// [`Kind::Unread`] where the dispatch is not an `INTERACTION_CREATE`,
    /// or its data is no interaction, or names no id, channel or member,
    /// as [`read`](Self::read) refuses one posted.
    pub fn read_dispatch(&self, dispatch: &Dispatch) -> Result<Vec<Interaction>, Error> {
        let vendor = self.vendor();
        let Taking::Discord { application } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        if dispatch.name() != INTERACTION_CREATE {
            return Err(Error::of(Kind::Unread, vendor));
        }
        discord::read(application, dispatch.data().as_bytes())
            .map(|read| vec![read])
            .ok_or_else(|| Error::of(Kind::Unread, vendor))
    }

    /// The body the delivery that `read` was read from is answered with at
    /// once, with `200 OK`, before its answer is worked: Discord's pong, or
    /// its word that the app is working, seen as `seen` says; an empty
    /// body for Slack, which shows nothing, where an answer to a slash command
    /// may be said [`at_once`](Self::at_once); `{}` for a Matrix transaction
    /// and a Teams activity; and for a press of a Teams card's button,
    /// `said`, as Teams shows the presser a message at once.
    ///
    /// None for an interaction Discord sends that is not read, whose
    /// answer Discord's documentation gives, and for a member typing,
    /// [`Interaction::Completing`], whose answer
    /// [`completed`](Self::completed) writes.
    #[must_use]
    pub fn acknowledgement(&self, read: &[Interaction], seen: Seen, said: &str) -> Option<String> {
        let first = read.first();
        match (&self.taking, first) {
            (Taking::Discord { .. }, Some(Interaction::Ping)) => {
                Some(New::Object(vec![("type", New::from(DISCORD_PONG))]).compact())
            }
            (Taking::Discord { .. }, Some(Interaction::Command(_) | Interaction::Press(_))) => {
                Some(callback::deferred(seen))
            }
            (Taking::Discord { .. }, _) => None,
            (Taking::Slack { .. }, _) => Some(String::new()),
            (Taking::Teams { .. }, Some(Interaction::Press(_))) => Some(
                New::Object(vec![
                    ("statusCode", New::from(200_u16)),
                    ("type", New::String(TEAMS_SHOWN)),
                    ("value", New::String(said)),
                ])
                .compact(),
            ),
            (Taking::Matrix { .. } | Taking::Teams { .. }, _) => Some("{}".to_owned()),
        }
    }

    /// The body the delivery that `read` was read from is answered with at
    /// once, with `200 OK`, where the app refuses it: for a press of a
    /// Teams card's button, an invoke, the error Teams shows the presser
    /// in place of the card's answer, its `code`, such as `BadRequest`, and
    /// `message` the app's own, with the status `400` it names.
    ///
    /// None for every other delivery, whose service takes no refusal in
    /// its answer: it is answered with its
    /// [`acknowledgement`](Self::acknowledgement), and the app says why
    /// in its answer.
    #[must_use]
    pub fn refusal(&self, read: &[Interaction], code: &str, message: &str) -> Option<String> {
        match (&self.taking, read.first()) {
            (Taking::Teams { .. }, Some(Interaction::Press(_))) => Some(
                New::Object(vec![
                    ("statusCode", New::from(400_u16)),
                    ("type", New::String(TEAMS_REFUSED)),
                    (
                        "value",
                        New::Object(vec![
                            ("code", New::String(code)),
                            ("message", New::String(message)),
                        ]),
                    ),
                ])
                .compact(),
            ),
            _ => None,
        }
    }
}

impl Inbox {
    /// Whether `verified` vouches for `body` in this inbox: it was checked
    /// under `scheme`, as `lunarlight-webhook` names the scheme it checked a
    /// delivery under, as a credential that signs nothing names no id and
    /// its scheme alone tells it from another's; over `body` itself, so that
    /// one kept or handed on vouches for no other; and with the inbox's own
    /// key where it is keyed.
    fn vouched(&self, verified: &Verified, scheme: &Scheme<'_>, body: &[u8]) -> bool {
        verified.scheme() == scheme.name()
            && verified.vouches_for(body)
            && self
                .key
                .as_deref()
                .is_none_or(|key| verified.key() == Some(key))
    }
}

/// What of `url` lies under `base`, where it does: nothing past `base`, or
/// a path that starts with `/`, and the whole URL printable ASCII. Every
/// URL a delivery names is held to a base this way, so that no answer goes
/// anywhere else, whatever a delivery says.
pub(crate) fn under<'u>(url: &'u str, base: &str) -> Option<&'u str> {
    url.strip_prefix(base)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        .filter(|_| url.bytes().all(|byte| byte.is_ascii_graphic()))
}

/// Whether `id` is a Matrix user id: `@`, a localpart, `:` and a server.
pub(crate) fn user_id(id: &str) -> bool {
    id.len() <= crate::answer::MOST_ID_BYTES
        && id
            .strip_prefix('@')
            .and_then(|rest| rest.split_once(':'))
            .is_some_and(|(local, server)| !local.is_empty() && !server.is_empty())
        && id.bytes().all(|byte| byte.is_ascii_graphic())
}

/// `body` read as one JSON object within `most` bytes and
/// [`MOST_DELIVERY_DEPTH`], none of whose members is named twice: every
/// delivery is an object whose members are read by name.
pub(crate) fn document(body: &[u8], most: usize) -> Option<Document<'_>> {
    let limits = Limits::default().bytes(most).depth(MOST_DELIVERY_DEPTH);
    parse_object(body, &Options::new().limits(limits)).ok()
}

/// `text`, where it is not empty.
pub(crate) fn given(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

/// `id`, where it is written as an id a service names a workspace, an
/// organization or a member by: not empty, within
/// [`MOST_ID_BYTES`](crate::MOST_ID_BYTES), of printable ASCII with no
/// quote or backslash, so that it is written back as it reads.
pub(crate) fn id_of(id: Option<&str>) -> Option<String> {
    id.filter(|id| {
        !id.is_empty()
            && id.len() <= crate::answer::MOST_ID_BYTES
            && id
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b'"' && byte != b'\\')
    })
    .map(ToOwned::to_owned)
}

/// The bearer token `headers` carries, where it is what `rules` ask, signed
/// with one of `keys` as `verifier` checks it, at the time `clock` tells.
async fn checked(
    rules: Rules,
    verifier: &impl Verifier,
    headers: &Headers,
    keys: &JwkSet,
    clock: &impl Clock,
) -> Result<IdToken, Refused> {
    let token = bearer(headers)?;
    Ok(rules.check(verifier, token.expose(), keys, clock).await?)
}

/// The rules a token for the Teams bot `app` of `cloud` is held to: the
/// cloud's own, or, where `issuer` is named, the same with that issuer alone
/// in place of the cloud's.
fn ruled(app: &str, cloud: Cloud, issuer: Option<&str>) -> Rules {
    match issuer {
        None => cloud.bot_framework().rules(app),
        Some(issuer) => Rules::jwt(issuer, app)
            .algorithms(&[Algorithm::RsaPkcs1Sha256])
            .leeway(BOT_FRAMEWORK_LEEWAY),
    }
}

#[cfg(test)]
mod tests;
