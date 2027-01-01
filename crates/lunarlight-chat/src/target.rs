//! Where a post is said, and how: a vendor, the way it is reached, and the
//! credential that reaches it.

use lunarlight_http::{Base, Credential, Plain, is_segment_value};
use lunarlight_secret::{Secret, SecretText};

use crate::act::segment;
use crate::error::{Error, Kind};
use crate::limits::Limits;
use crate::marked::Marked;
use crate::mention::slack_id;
use crate::vendor::Vendor;

/// Slack's Web API, where `chat.postMessage` is: `slack`'s one spelling
/// of it, with no `/` at its end, as every base here is written.
pub use lunarlight_slack::API as SLACK_API;
/// Discord's API at the version this crate writes for
/// (<https://discord.com/developers/docs/reference#api-versioning>).
pub const DISCORD_API: &str = "https://discord.com/api/v10";
/// The most bytes of a channel or a room a target names.
pub const MOST_PLACE_BYTES: usize = 255;
/// The most bytes of an ntfy topic's name, which is written in ASCII
/// letters, digits, `-` and `_` (<https://docs.ntfy.sh/publish/>).
pub const MOST_NTFY_TOPIC_BYTES: usize = 64;
/// The most digits of a Discord id, a snowflake: a 64-bit number
/// (<https://discord.com/developers/docs/reference#snowflakes>).
pub(crate) const SNOWFLAKE_DIGITS: usize = 20;
/// What a Teams channel's conversation names a thread in it by, before the
/// id of the thread's first message
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/send-proactive-messages>).
pub(crate) const TEAMS_THREAD: &str = ";messageid=";

/// The `User-Agent` a Discord bot names where the caller names none: Discord
/// refuses a bot's request without one of this form
/// (<https://discord.com/developers/docs/reference#user-agent>).
const DISCORD_AGENT: &str = concat!(
    "DiscordBot (https://github.com/nightworksio/lunarlight, ",
    env!("CARGO_PKG_VERSION"),
    ")"
);

/// How a target is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Way {
    /// An incoming webhook, whose URL is the credential: Slack's,
    /// Discord's, or a Teams Workflows webhook; or a whole URL the caller
    /// gave, of whatever takes JSON or of an Apprise API, which may be
    /// guarded beside it, by the target's `guard`.
    Webhook {
        /// The webhook's URL; none for one that is not addressed, which
        /// no request is written to.
        url: Option<Secret<String>>,
    },
    /// An API at `base`, reached with `token`, posting to `place`: a Slack
    /// channel, a Discord channel, a Matrix room, a Teams bot's
    /// conversation.
    Api {
        /// The API's base, with no `/` at its end.
        base: String,
        /// The token every request carries, checked when it was given;
        /// none for a bot that is not signed in, whose requests carry no
        /// credential.
        token: Option<Credential>,
        /// The channel or the room.
        place: String,
    },
    /// An API at `base`, reached with `token`, in no place of it: what a
    /// bot does for its app, its server or its account, and the answer to
    /// what it was sent, need none. Every act in a place asks for
    /// [`Api`](Self::Api), so none is ever written to an empty one.
    Unplaced {
        /// The API's base, with no `/` at its end.
        base: String,
        /// The token every request but an answer carries, checked when it
        /// was given; none for an app that holds none, of which nothing but
        /// answers is asked.
        token: Option<Credential>,
    },
    /// A server at `base`, reached with `token`: Mastodon's, posting as
    /// the account the token is, or Gotify's, posting as the application
    /// the token is.
    Server {
        /// The server's base, with no `/` at its end.
        base: String,
        /// The account's or the application's token, checked when it was
        /// given.
        token: Credential,
    },
    /// An ntfy topic, or a configuration an Apprise API keeps, on the
    /// server at `base`, reached with `access` where it is guarded.
    /// Whoever knows the name of one that is not guarded posts to it, so
    /// the name is a secret.
    Topic {
        /// The server's base, with no `/` at its end.
        base: String,
        /// The topic, or the configuration's key.
        topic: Secret<String>,
        /// What it is guarded by, where it is.
        access: Option<Access>,
    },
}

/// What a guarded topic or receiver is reached with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Access {
    /// An access token, checked when it was given.
    Token(Credential),
    /// A name and a password, as the `Authorization` they are carried in.
    Login(SecretText),
}

/// Who sees a Mastodon status
/// (<https://docs.joinmastodon.org/methods/statuses/#create>).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Visibility {
    /// Everyone, on the public timelines too.
    #[default]
    Public,
    /// Everyone, kept off the public timelines.
    Unlisted,
    /// The account's followers alone.
    Private,
}

impl Visibility {
    /// The visibility as the Mastodon API spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Unlisted => "unlisted",
            Self::Private => "private",
        }
    }
}

/// How each status of a post to Mastodon is written: who sees it, the
/// language it is in, the warning it is shown behind, and what the server
/// counts a web address as.
///
/// ```
/// use lunarlight_chat::{Statuses, Visibility};
///
/// let statuses = Statuses::new()
///     .visibility(Visibility::Unlisted)
///     .language("en")?
///     .warning("release notes");
/// assert_eq!(statuses.url_length(), 23);
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statuses {
    visibility: Visibility,
    language: Option<String>,
    warning: Option<String>,
    url_length: usize,
}

impl Statuses {
    /// Public statuses in no language named, behind no warning, on a server
    /// that counts a web address as [`MASTODON_URL_LENGTH`](crate::MASTODON_URL_LENGTH).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            visibility: Visibility::Public,
            language: None,
            warning: None,
            url_length: crate::vendor::MASTODON_URL_LENGTH,
        }
    }

    /// The same, seen by those `visibility` says.
    #[must_use]
    pub fn visibility(self, visibility: Visibility) -> Self {
        Self { visibility, ..self }
    }

    /// The same, in the language `code` names.
    ///
    /// # Errors
    ///
    /// [`Kind::BadLanguage`] where `code` is not two or three lower-case
    /// ASCII letters, as ISO 639 writes a language.
    pub fn language(self, code: &str) -> Result<Self, Error> {
        let written =
            (2..=3).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_lowercase());
        if !written {
            return Err(Error::of(Kind::BadLanguage, Vendor::Mastodon));
        }
        Ok(Self {
            language: Some(code.to_owned()),
            ..self
        })
    }

    /// The same, each status shown behind the content warning `warning`,
    /// which Mastodon counts with the status. A warning of nothing but
    /// white space is none.
    #[must_use]
    pub fn warning(self, warning: &str) -> Self {
        let warning = warning.split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            warning: (!warning.is_empty()).then_some(warning),
            ..self
        }
    }

    /// The same, on a server that counts a web address as `characters`,
    /// its `characters_reserved_per_url`.
    #[must_use]
    pub fn counting_urls_as(self, characters: usize) -> Self {
        Self {
            url_length: characters,
            ..self
        }
    }

    /// Who sees each status.
    #[must_use]
    pub const fn seen_by(&self) -> Visibility {
        self.visibility
    }

    /// The language each status is in, where one is named.
    #[must_use]
    pub fn language_code(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// The warning each status is shown behind, where there is one.
    #[must_use]
    pub fn content_warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    /// What the server counts a web address as.
    #[must_use]
    pub const fn url_length(&self) -> usize {
        self.url_length
    }
}

impl Default for Statuses {
    fn default() -> Self {
        Self::new()
    }
}

/// How long a Discord thread is left without a message before Discord
/// archives it, out of sight in the channel's list until someone writes in
/// it again: one of the four durations Discord takes
/// (<https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel>,
/// `auto_archive_duration`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArchiveAfter {
    /// An hour.
    Hour,
    /// A day.
    Day,
    /// Three days.
    ThreeDays,
    /// A week.
    Week,
}

impl ArchiveAfter {
    /// Every duration, from the shortest.
    pub const ALL: [Self; 4] = [Self::Hour, Self::Day, Self::ThreeDays, Self::Week];

    /// The duration's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::ThreeDays => "three_days",
            Self::Week => "week",
        }
    }

    /// The duration in minutes, as Discord takes it.
    #[must_use]
    pub const fn minutes(self) -> u32 {
        match self {
            Self::Hour => 60,
            Self::Day => 1_440,
            Self::ThreeDays => 4_320,
            Self::Week => 10_080,
        }
    }
}

/// Where a Teams bot posts each message of a post after the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Later {
    /// In the channel, each after the one before it.
    InChannel,
    /// As a reply in the thread the first opens.
    InThread,
}

/// What each section of an answer to Slack is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sections {
    /// A message of its own.
    Messages,
    /// A block of one message, which holds as many as it may.
    Blocks,
}

/// What a Gotify notice is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Notices {
    /// Markdown.
    Markdown,
    /// Plain text.
    Plain,
}

/// How much of a webhook's URL a request made from it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// Its origin, `https://` and its host, the rest held.
    Origin,
    /// Nothing of it: the whole URL is one secret.
    Nothing,
}

/// Where a post is said: a vendor, the way it is reached, the credential
/// that reaches it, and the limits each message is held to.
///
/// Its `Debug` shows no credential: a webhook's URL and every token is a
/// [`Secret`]. A request shows a webhook's URL by its origin alone, and
/// nothing of it where the target is [`sealed`](Self::sealed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub(crate) vendor: Vendor,
    pub(crate) way: Way,
    pub(crate) agent: Option<String>,
    pub(crate) limits: Limits,
    pub(crate) statuses: Statuses,
    pub(crate) priority: Option<u8>,
    /// What each ntfy notice is tagged with, or which services of an
    /// Apprise configuration are notified.
    pub(crate) tags: Vec<String>,
    /// What an Apprise notice tells of.
    pub(crate) tone: Option<Tone>,
    pub(crate) marking: String,
    pub(crate) single: bool,
    /// Whether it posts into a Discord forum, where each post opens a
    /// thread of its own and every message after the first is in it.
    pub(crate) forum: bool,
    /// How long a thread a Discord bot opens is left before it is
    /// archived, where the caller says; the channel's own default where
    /// not.
    pub(crate) archive: Option<ArchiveAfter>,
    /// Whether a post's marker takes the place of its link's own fragment,
    /// where the marker is written on the link.
    pub(crate) replacing: bool,
    /// Where a post's marker is written: where the target reads it back,
    /// or on a Discord webhook's link too.
    pub(crate) marked: Marked,
    /// Where a Teams bot posts each message after the first.
    pub(crate) later: Later,
    /// The Slack workspace every Web API call names, where the app is
    /// installed across an organization.
    pub(crate) team: Option<String>,
    /// How much of a webhook's URL a request shows.
    pub(crate) shown: Shown,
    /// The client token a Gotify server's notices are read back with,
    /// which its application's token does not do.
    pub(crate) reader: Option<Credential>,
    /// What each section of an answer to Slack is.
    pub(crate) sections: Sections,
    /// Where it may be reached over plain `http`: this machine alone, but
    /// for a server the caller runs and says may be anywhere.
    pub(crate) http: Plain,
    /// What a Gotify notice is written in.
    pub(crate) notices: Notices,
    /// What a whole URL the caller gave is guarded by, where it is.
    pub(crate) guard: Option<Access>,
    /// The services an Apprise API at an address is told to notify, each a
    /// URL that holds its credential.
    pub(crate) services: Vec<Secret<String>>,
}

impl Target {
    /// A target of `vendor`, reached `way`.
    fn reached(vendor: Vendor, way: Way) -> Self {
        Self {
            vendor,
            way,
            agent: None,
            limits: Limits::new(),
            statuses: Statuses::new(),
            priority: None,
            tags: Vec::new(),
            tone: None,
            marking: crate::history::MARKING.to_owned(),
            single: false,
            forum: false,
            archive: None,
            replacing: false,
            marked: Marked::WhereRead,
            later: Later::InChannel,
            team: None,
            shown: Shown::Origin,
            reader: None,
            sections: Sections::Messages,
            http: Plain::Loopback,
            notices: Notices::Markdown,
            guard: None,
            services: Vec::new(),
        }
    }

    /// The incoming webhook of `vendor` at `url`.
    fn webhook(vendor: Vendor, url: Secret<String>) -> Result<Self, Error> {
        Self::webhook_over(vendor, url, Plain::Loopback)
    }

    /// The same, over plain `http` where `http` lets it be.
    fn webhook_over(vendor: Vendor, url: Secret<String>, http: Plain) -> Result<Self, Error> {
        Base::endpoint(url.expose(), http).map_err(|_| Error::of(Kind::BadUrl, vendor))?;
        Ok(Self {
            http,
            ..Self::reached(vendor, Way::Webhook { url: Some(url) })
        })
    }

    /// The API of `vendor` at `base`, reached with `token`, or unsigned
    /// where it is given none, posting to `place`.
    fn api(
        vendor: Vendor,
        base: &str,
        token: Option<Secret<String>>,
        place: &str,
        named: fn(&str) -> bool,
    ) -> Result<Self, Error> {
        let place = placed(vendor, place, named)?;
        let token = token.map(|token| carried(token, vendor)).transpose()?;
        Ok(Self::reached(
            vendor,
            Way::Api {
                base: base.to_owned(),
                token,
                place,
            },
        ))
    }

    /// A Slack incoming webhook at `url`, which Slack gives as
    /// `https://hooks.slack.com/services/…`
    /// (<https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks/>).
    /// A message after the first is posted after it in the channel: a
    /// webhook cannot reply in a thread.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `url` is not `https`, or plain `http` to this
    /// machine, or has a login or a fragment.
    pub fn slack_webhook(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook(Vendor::Slack, url)
    }

    /// Slack's Web API at [`SLACK_API`], posting to `channel` with the bot
    /// token `token`, granted `chat:write`, through `chat.postMessage`
    /// (<https://docs.slack.dev/reference/methods/chat.postMessage/>). A
    /// message after the first is a reply in its thread.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPlace`] where `channel` is empty, longer than
    /// [`MOST_PLACE_BYTES`], holds a byte that is not printable ASCII, or
    /// is `.` or `..`, which a URL's path reads as a step and not as a
    /// name; [`Kind::BadToken`] where `token` is no [`Credential`] a header
    /// carries as it is written.
    pub fn slack(token: Secret<String>, channel: &str) -> Result<Self, Error> {
        Self::api(Vendor::Slack, SLACK_API, Some(token), channel, printable)
    }

    /// A Discord webhook at `url`, which Discord gives as
    /// `https://discord.com/api/webhooks/…`
    /// (<https://discord.com/developers/docs/resources/webhook#execute-webhook>).
    /// Each message is posted with `wait=true`, so Discord answers with it
    /// and its id is read.
    ///
    /// # Errors
    ///
    /// As [`slack_webhook`](Self::slack_webhook).
    pub fn discord_webhook(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook(Vendor::Discord, url)
    }

    /// Discord's API at [`DISCORD_API`], posting to the channel `channel`
    /// as the bot whose token is `token`
    /// (<https://discord.com/developers/docs/resources/message#create-message>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadPlace`] where `channel` is not a Discord id: 1 to 20
    /// digits; [`Kind::BadToken`] as [`slack`](Self::slack).
    pub fn discord(token: Secret<String>, channel: &str) -> Result<Self, Error> {
        Self::api(
            Vendor::Discord,
            DISCORD_API,
            Some(token),
            channel,
            snowflake,
        )
    }

    /// The Discord forum `forum`, posted to as the bot whose token is
    /// `token`: each post opens a thread of its own in the forum, named by
    /// its title, and every message after the first is posted in it
    /// (<https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel>).
    /// It is [`discord`](Self::discord) made [`forum`](Self::forum).
    ///
    /// # Errors
    ///
    /// As [`discord`](Self::discord).
    pub fn discord_forum(token: Secret<String>, forum: &str) -> Result<Self, Error> {
        Self::discord(token, forum)?.forum()
    }

    /// A Teams Workflows webhook at `url`, as the workflow's trigger "When
    /// a Teams webhook request is received" shows it
    /// (<https://learn.microsoft.com/en-us/microsoftteams/platform/webhooks-and-connectors/how-to/add-incoming-webhook>).
    /// A message after the first is posted after it.
    ///
    /// # Errors
    ///
    /// As [`slack_webhook`](Self::slack_webhook).
    pub fn teams_webhook(url: Secret<String>) -> Result<Self, Error> {
        Self::webhook(Vendor::Teams, url)
    }

    /// The Matrix room `room` on the homeserver at `homeserver`, posted to
    /// as the account whose access token is `token`
    /// (<https://spec.matrix.org/latest/client-server-api/#put_matrixclientv3roomsroomidsendeventtypetxnid>).
    /// A message after the first is a reply in the thread the first opens.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `homeserver` is no base, as
    /// [`slack_webhook`](Self::slack_webhook) refuses a URL, or has a
    /// query; [`Kind::BadPlace`] where `room` is not a room's id, `!` and
    /// printable ASCII, at most [`MOST_PLACE_BYTES`]; [`Kind::BadToken`] as
    /// [`slack`](Self::slack).
    pub fn matrix(homeserver: &str, token: Secret<String>, room: &str) -> Result<Self, Error> {
        let base = base(homeserver, Vendor::Matrix)?;
        Self::api(Vendor::Matrix, &base, Some(token), room, room_id)
    }

    /// The Mastodon account whose access token is `token`, granted
    /// `write:statuses`, on the server at `server`, writing each status as
    /// `statuses` says (<https://docs.joinmastodon.org/methods/statuses/#create>).
    /// A status after the first is a reply to the one before it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `server` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadToken`] as
    /// [`slack`](Self::slack).
    pub fn mastodon(
        server: &str,
        token: Secret<String>,
        statuses: Statuses,
    ) -> Result<Self, Error> {
        let base = base(server, Vendor::Mastodon)?;
        let token = carried(token, Vendor::Mastodon)?;
        Ok(Self {
            statuses,
            ..Self::reached(Vendor::Mastodon, Way::Server { base, token })
        })
    }

    /// A Teams bot posting to the conversation `conversation` through the
    /// Bot Framework's service at `service`, with the access token `token`
    /// its [`Cloud::sign_in`](crate::Cloud::sign_in) was answered
    /// (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-send-and-receive-messages?view=azure-bot-service-4.0>).
    /// The service is the one an activity from Teams named as its
    /// `serviceUrl`, or the cloud's own
    /// [`Cloud::service`](crate::Cloud::service) for a message no activity
    /// asked for. The token lasts about an hour, so a target is
    /// [`signed`](Self::signed) anew with each token the bot signs in for.
    /// A message after the first is posted after it in the conversation,
    /// and each is held to
    /// [`MOST_TEAMS_BOT_BYTES`](crate::MOST_TEAMS_BOT_BYTES) as UTF-16.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `service` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadPlace`] where
    /// `conversation` is not a place as [`slack`](Self::slack) takes a
    /// channel; [`Kind::BadToken`] as [`slack`](Self::slack).
    pub fn teams_bot(
        service: &str,
        token: Secret<String>,
        conversation: &str,
    ) -> Result<Self, Error> {
        let service = base(service, Vendor::Teams)?;
        Self::api(
            Vendor::Teams,
            &service,
            Some(token),
            conversation,
            printable,
        )
    }

    /// The same target, its API at `base`: Slack's or Discord's somewhere
    /// else, such as a server on this machine that stands in for it in a
    /// test, or another homeserver or server. One made to be reached over
    /// plain `http` anywhere, as
    /// [`ntfy_allowing_http`](Self::ntfy_allowing_http) is, may be at such a
    /// base too, where any other is refused one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no base, as [`matrix`](Self::matrix)
    /// refuses one; [`Kind::Unsupported`] for a webhook, whose URL is whole.
    pub fn at(self, base_url: &str) -> Result<Self, Error> {
        let (vendor, http) = (self.vendor, self.http);
        let way = match self.way {
            Way::Webhook { .. } => return Err(Error::of(Kind::Unsupported, vendor)),
            Way::Api { token, place, .. } => Way::Api {
                base: base_over(base_url, vendor, http)?,
                token,
                place,
            },
            Way::Unplaced { token, .. } => Way::Unplaced {
                base: base_over(base_url, vendor, http)?,
                token,
            },
            Way::Server { token, .. } => Way::Server {
                base: base_over(base_url, vendor, http)?,
                token,
            },
            Way::Topic { topic, access, .. } => Way::Topic {
                base: base_over(base_url, vendor, http)?,
                topic,
                access,
            },
        };
        Ok(Self { way, ..self })
    }

    /// The same Matrix target in the room `room`, on the same homeserver
    /// and with the same token: another room its user is in, such as one
    /// whose members a [restricted](crate::JoinRules::rooms) room lets in.
    /// Everything else the target was told is kept. One in no room
    /// ([`matrix_unplaced`](Self::matrix_unplaced)) is given one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is no Matrix room's;
    /// [`Kind::BadPlace`] where `room` is not a room's id, as
    /// [`matrix`](Self::matrix) refuses one.
    pub fn in_room(self, room: &str) -> Result<Self, Error> {
        let vendor = self.vendor;
        let (base, token) = match (self.way, vendor) {
            (Way::Api { base, token, .. }, Vendor::Matrix) => (base, token),
            (Way::Unplaced { base, token }, Vendor::Matrix) => (base, token),
            _ => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        let way = Way::Api {
            base,
            token,
            place: placed(vendor, room, room_id)?,
        };
        Ok(Self { way, ..self })
    }

    /// The same Discord target, posting into a forum, where each post is a
    /// thread of its own: a bot's first message opens it, named by the
    /// post's title, and a webhook's first message names it as
    /// `thread_name`
    /// (<https://discord.com/developers/docs/resources/webhook#execute-webhook>).
    /// Discord names the thread by the id of the message that opens it, so
    /// every message after the first is posted in the thread the first
    /// message's id names. The name is the title as it reads, shortened to
    /// [`MOST_DISCORD_THREAD_NAME_CHARS`](crate::MOST_DISCORD_THREAD_NAME_CHARS)
    /// between graphemes and ended with `…` where it was cut.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not Discord's, and for a
    /// Discord webhook whose URL names a thread as `thread_id`, which posts
    /// into that thread and opens none, or a bot in no channel.
    pub fn forum(self) -> Result<Self, Error> {
        let threaded = matches!(
            &self.way,
            Way::Webhook { url: Some(url) } if crate::answer::names_thread(url.expose())
        );
        if self.vendor != Vendor::Discord || threaded || !self.is_placed() {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            forum: true,
            ..self
        })
    }

    /// Whether it posts into a Discord forum, each post a thread of its own.
    #[must_use]
    pub const fn is_forum(&self) -> bool {
        self.forum
    }

    /// The same Discord bot, each thread it opens archived once it has been
    /// left `after` with no message: a forum post's, and a thread opened
    /// from a message posted. Where none is given, Discord archives a
    /// thread after the channel's own default.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot: a
    /// webhook's thread is archived after the channel's default alone.
    pub fn archive_after(self, after: ArchiveAfter) -> Result<Self, Error> {
        if self.vendor != Vendor::Discord || !matches!(self.way, Way::Api { .. }) {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            archive: Some(after),
            ..self
        })
    }

    /// The same Teams bot, each message of a post after the first posted
    /// as a reply in the thread the first opens, through the conversation's
    /// `replyChains`, which Microsoft marks as a preview
    /// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads>).
    /// Where it is not threaded, each is a message of its own in the
    /// channel, after the one before it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Teams bot, since a
    /// Workflows webhook posts into no thread, and for a bot whose
    /// conversation names a message as `;messageid=`, which posts into
    /// that message's thread already.
    pub fn threaded(self) -> Result<Self, Error> {
        if !self.is_teams_bot() || self.in_reply_chain() {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            later: Later::InThread,
            ..self
        })
    }

    /// Whether a Teams bot posts each message after the first in the
    /// first's thread.
    #[must_use]
    pub const fn is_threaded(&self) -> bool {
        matches!(self.later, Later::InThread)
    }

    /// How long a thread it opens is left before it is archived, where the
    /// caller says.
    #[must_use]
    pub const fn archived_after(&self) -> Option<ArchiveAfter> {
        self.archive
    }

    /// The same target, as an app installed across a Slack Enterprise Grid
    /// organization, posting in its workspace `team`. A token the
    /// organization grants reaches each of its workspaces, so Slack asks
    /// every Web API call to name the one it is for as `team_id`
    /// (<https://docs.slack.dev/reference/methods/chat.postMessage/>), and
    /// every request this target writes to Slack's Web API names it: a
    /// message posted, edited, deleted, pinned or unpinned, who the target
    /// posts as, a page of history and a message's permalink.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API: a webhook
    /// posts to the one channel it was made for; [`Kind::BadPlace`] where
    /// `team` is not written as a workspace's id: `T`, then at least two
    /// upper-case ASCII letters or digits, at most [`MOST_PLACE_BYTES`].
    pub fn in_team(self, team: &str) -> Result<Self, Error> {
        if self.vendor != Vendor::Slack || self.api_base().is_none() {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        if team.len() > MOST_PLACE_BYTES || !slack_id(team, &['T']) {
            return Err(Error::of(Kind::BadPlace, self.vendor));
        }
        Ok(Self {
            team: Some(team.to_owned()),
            ..self
        })
    }

    /// The Slack workspace every Web API call names, where the target is
    /// [`in_team`](Self::in_team).
    #[must_use]
    pub fn team(&self) -> Option<&str> {
        self.team.as_deref()
    }

    /// The `team_id` a query names, after `joint`, where the target is in
    /// a team; nothing otherwise.
    pub(crate) fn team_query(&self, joint: char) -> String {
        self.team
            .as_deref()
            .map(|team| format!("{joint}team_id={}", segment(team)))
            .unwrap_or_default()
    }

    /// The same, each request saying it is sent by `agent` in its
    /// `User-Agent`. A Discord bot names one of its own where none is
    /// given, as Discord asks.
    #[must_use]
    pub fn identified(self, agent: &str) -> Self {
        Self {
            agent: Some(agent.to_owned()),
            ..self
        }
    }

    /// The same, each message held to `limits` in place of the vendor's
    /// own.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The same, cutting each post to one message: where its text does not
    /// fit, as much of it as fits, ended with `…`, and nothing after it. A
    /// target continues a text in the messages after the first unless it is
    /// single.
    #[must_use]
    pub fn single(self) -> Self {
        Self {
            single: true,
            ..self
        }
    }

    /// Whether it cuts each post to one message.
    #[must_use]
    pub const fn is_single(&self) -> bool {
        self.single
    }

    /// The same target, marking each post under `name` in place of
    /// [`MARKING`](crate::MARKING): the name Slack's metadata is typed by,
    /// with `_` for each `.`, the member of a Matrix event's content,
    /// `name` and `.marker`, a Gotify notice's extra, `name` and `::mark`,
    /// and a link's fragment, `name`, `-` and the
    /// marker. An application gives a name of its own, so that it finds
    /// its posts and no other's. Gotify keeps the extras of `client`,
    /// `android`, `ios` and `server` for itself
    /// (<https://gotify.net/docs/msgextras>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadMarker`] where `name` is not 1 to
    /// [`MOST_MARKING_BYTES`](crate::MOST_MARKING_BYTES) lower-case ASCII
    /// letters, digits, `_` and `.`, beginning with a letter and ending
    /// with a letter or a digit.
    pub fn marking(self, name: &str) -> Result<Self, Error> {
        if !crate::history::marking_name(name) {
            return Err(Error::of(Kind::BadMarker, self.vendor));
        }
        Ok(Self {
            marking: name.to_owned(),
            ..self
        })
    }

    /// The same target, a post's marker written on a link that has a
    /// fragment of its own in its place: a Discord bot's and a Mastodon
    /// post's marker is written as its link's fragment, and a link that
    /// has one is otherwise posted as it is, unmarked. A fragment that
    /// names a part of the page is lost, so the caller says it may be.
    #[must_use]
    pub fn replacing_fragments(self) -> Self {
        Self {
            replacing: true,
            ..self
        }
    }

    /// Whether a post's marker takes the place of its link's own fragment.
    #[must_use]
    pub const fn replaces_fragments(&self) -> bool {
        self.replacing
    }

    /// The name each post is marked under.
    #[must_use]
    pub fn marking_name(&self) -> &str {
        &self.marking
    }

    /// The priority each notice is given, where one is.
    #[must_use]
    pub const fn notice_priority(&self) -> Option<u8> {
        self.priority
    }

    /// The vendor.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        self.vendor
    }

    /// Whether it is reached through an incoming webhook, or at another
    /// whole URL the caller gave.
    #[must_use]
    pub const fn is_webhook(&self) -> bool {
        matches!(self.way, Way::Webhook { .. })
    }

    /// Whether it is a Teams bot whose conversation names a message as
    /// [`TEAMS_THREAD`], so that it posts into that message's reply chain
    /// already, and opens none of its own.
    pub(crate) fn in_reply_chain(&self) -> bool {
        self.is_teams_bot()
            && matches!(&self.way, Way::Api { place, .. } if place.contains(TEAMS_THREAD))
    }

    /// Whether it is a Teams bot, which posts through the Bot Framework.
    pub(crate) const fn is_teams_bot(&self) -> bool {
        matches!((self.vendor, &self.way), (Vendor::Teams, Way::Api { .. }))
    }

    /// The most of a whole message where its limits name none: a Teams
    /// bot's [`MOST_TEAMS_BOT_BYTES`](crate::MOST_TEAMS_BOT_BYTES), and the
    /// vendor's own otherwise.
    pub(crate) const fn most_message(&self) -> Option<usize> {
        if self.is_teams_bot() {
            Some(crate::bot::MOST_TEAMS_BOT_BYTES)
        } else {
            self.vendor.message()
        }
    }

    /// The base of its vendor's API, in a place of it or in none; nothing
    /// for a target reached another way.
    pub(crate) fn api_base(&self) -> Option<&str> {
        match &self.way {
            Way::Api { base, .. } | Way::Unplaced { base, .. } => Some(base),
            Way::Webhook { .. } | Way::Server { .. } | Way::Topic { .. } => None,
        }
    }

    /// The limits each message is held to.
    #[must_use]
    pub const fn held_to(&self) -> Limits {
        self.limits
    }

    /// The `User-Agent` its requests name, where they name one.
    pub(crate) fn agent(&self) -> Option<&str> {
        match (&self.agent, self.vendor, &self.way) {
            (Some(agent), _, _) => Some(agent),
            (None, Vendor::Discord, Way::Api { .. } | Way::Unplaced { .. }) => Some(DISCORD_AGENT),
            _ => None,
        }
    }
}

/// `place` as one of `vendor`'s that `named` says it writes so.
///
/// # Errors
///
/// [`Kind::BadPlace`] where it is not.
fn placed(vendor: Vendor, place: &str, named: fn(&str) -> bool) -> Result<String, Error> {
    // A place is written as a segment of a path, which nothing, `.` and
    // `..` are not: whoever reads a URL takes a dot as a step through its
    // path, however it is written.
    if !is_segment_value(place) || place.len() > MOST_PLACE_BYTES || !named(place) {
        return Err(Error::of(Kind::BadPlace, vendor));
    }
    Ok(place.to_owned())
}

/// `token` checked as one a header carries as it is written, which
/// `vendor` takes it in.
///
/// # Errors
///
/// [`Kind::BadToken`] where it is not.
pub(crate) fn carried(token: Secret<String>, vendor: Vendor) -> Result<Credential, Error> {
    Credential::new(token).map_err(|_| Error::of(Kind::BadToken, vendor))
}

/// `text` as the base of an API of `vendor`, with no `/` at its end.
pub(crate) fn base(text: &str, vendor: Vendor) -> Result<String, Error> {
    base_over(text, vendor, Plain::Loopback)
}

/// The same, over plain `http` where `http` lets it be.
fn base_over(text: &str, vendor: Vendor, http: Plain) -> Result<String, Error> {
    let base = Base::new(text, http).map_err(|_| Error::of(Kind::BadUrl, vendor))?;
    Ok(base.as_str().trim_end_matches('/').to_owned())
}

/// Whether `place` is printable ASCII, as a Slack channel's id or name is.
fn printable(place: &str) -> bool {
    place.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Whether `id` is written as a Discord id: digits alone, no more than a
/// snowflake has.
pub(crate) fn snowflake(id: &str) -> bool {
    !id.is_empty() && id.len() <= SNOWFLAKE_DIGITS && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether `room` is written as a Matrix room's id: `!`, then printable
/// ASCII (<https://spec.matrix.org/latest/appendices/#room-ids>).
pub(crate) fn room_id(room: &str) -> bool {
    room.strip_prefix('!')
        .is_some_and(|rest| !rest.is_empty() && printable(rest))
}

mod credential;
mod notice;
mod unplaced;

pub use notice::Tone;

#[cfg(test)]
mod tests;
