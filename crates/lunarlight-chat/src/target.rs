//! Where a post is said, and how: a vendor, the way it is reached, and the
//! credential that reaches it.

use lunarlight_http::{Base, Credential, Plain};
use lunarlight_secret::Secret;

use crate::act::{segment, steps};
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
    /// Discord's, or a Teams Workflows webhook.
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
    /// An ntfy topic on the server at `base`, reached with `token` where
    /// the topic is guarded by one. Whoever knows the name of a topic that
    /// is not guarded reads it and writes to it, so the name is a secret.
    Topic {
        /// The server's base, with no `/` at its end.
        base: String,
        /// The topic.
        topic: Secret<String>,
        /// The access token, checked when it was given, where there is one.
        token: Option<Credential>,
    },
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
            marking: crate::history::MARKING.to_owned(),
            single: false,
            forum: false,
            archive: None,
            replacing: false,
            marked: Marked::WhereRead,
            later: Later::InChannel,
            team: None,
            shown: Shown::Origin,
        }
    }

    /// The incoming webhook of `vendor` at `url`.
    fn webhook(vendor: Vendor, url: Secret<String>) -> Result<Self, Error> {
        Base::endpoint(url.expose(), Plain::Loopback)
            .map_err(|_| Error::of(Kind::BadUrl, vendor))?;
        Ok(Self::reached(vendor, Way::Webhook { url: Some(url) }))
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
        // A place is written as a segment of a path, where `.` and `..`
        // are steps.
        if place.is_empty() || place.len() > MOST_PLACE_BYTES || steps(place) || !named(place) {
            return Err(Error::of(Kind::BadPlace, vendor));
        }
        let token = token.map(|token| carried(token, vendor)).transpose()?;
        Ok(Self::reached(
            vendor,
            Way::Api {
                base: base.to_owned(),
                token,
                place: place.to_owned(),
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

    /// A Teams Workflows webhook that is not addressed: it cuts a post as
    /// [`teams_webhook`](Self::teams_webhook) does, and reads an answer,
    /// and writes no request until it is [`addressed`](Self::addressed).
    ///
    /// A webhook's URL is a credential, and how a post is cut does not
    /// depend on it: what cuts a post, to show it or to count its
    /// messages, then holds no credential at all, and only what sends it
    /// is given the URL.
    ///
    /// ```
    /// use lunarlight_chat::{Kind, Post, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let target = Target::teams_webhook_unaddressed();
    /// let thread = target.cut(&Post::new("Release 2.0", "It is out.")?)?;
    /// let unsent = target.request(&thread, 0, &[]).unwrap_err();
    /// assert_eq!(unsent.reason(), Kind::BadUrl);
    ///
    /// let url = Secret::new("https://example.webhook.office.com/workflows/abc".to_owned());
    /// let request = target.addressed(url)?.sealed()?.request(&thread, 0, &[])?;
    /// assert_eq!(request.url.redacted(), "[REDACTED]");
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    #[must_use]
    pub fn teams_webhook_unaddressed() -> Self {
        Self::reached(Vendor::Teams, Way::Webhook { url: None })
    }

    /// The same webhook, at `url` in place of the URL it had, or of none:
    /// one that was [not addressed](Self::teams_webhook_unaddressed), or
    /// one its chat issued anew. Everything else the target was told is
    /// kept, so a thread it cut is one it sends.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is no webhook, and for a
    /// Discord [`forum`](Self::forum) given a URL that names a thread;
    /// [`Kind::BadUrl`] as [`slack_webhook`](Self::slack_webhook).
    pub fn addressed(self, url: Secret<String>) -> Result<Self, Error> {
        let vendor = self.vendor;
        let threaded = self.forum && crate::answer::names_thread(url.expose());
        if !self.is_webhook() || threaded {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let Self { way, .. } = Self::webhook(vendor, url)?;
        Ok(Self { way, ..self })
    }

    /// Whether a request can be written to it: any target but a webhook
    /// that is [not addressed](Self::teams_webhook_unaddressed).
    #[must_use]
    pub const fn is_addressed(&self) -> bool {
        !matches!(self.way, Way::Webhook { url: None })
    }

    /// The same webhook, each request showing nothing of its URL.
    ///
    /// A request shows a webhook's URL by its origin, `https://` and its
    /// host, and holds the rest, so that a log says where a request went
    /// and not the credential it went with. Where the host says too much,
    /// as the host of a Teams workflow names the region and the
    /// environment it runs in, a sealed target holds all of it: the
    /// request's `Debug` and `Display` show the URL as one secret, under
    /// the name the caller gave it, bound to the hosts it was bound to.
    /// What this crate adds to it, as Discord's `wait=true`, is no secret
    /// and is shown.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is no webhook: its URL is
    /// no credential.
    pub fn sealed(self) -> Result<Self, Error> {
        if !self.is_webhook() {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            shown: Shown::Nothing,
            ..self
        })
    }

    /// Whether each request shows nothing of its webhook's URL.
    #[must_use]
    pub const fn is_sealed(&self) -> bool {
        matches!(self.shown, Shown::Nothing)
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

    /// A Teams bot posting to `conversation` through `service`, as
    /// [`teams_bot`](Self::teams_bot) names them, that is not signed in.
    ///
    /// A bot signs in over the network, and what it posts is decided
    /// before that: this target cuts a post, writes each request and reads
    /// each answer as a signed one does. Its requests carry no
    /// `Authorization`, so the caller that holds the token adds it to
    /// each as it is sent, with [`Request::bearer`](lunarlight_http::Request::bearer),
    /// or makes the target [`signed`](Self::signed) once the bot is.
    ///
    /// ```
    /// use lunarlight_chat::{Cloud, Post, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let service = Cloud::Public.service();
    /// let target = Target::teams_bot_unsigned(service, "19:abc@thread.tacv2")?;
    /// assert!(!target.is_signed());
    /// let thread = target.cut(&Post::new("Release 2.0", "It is out.")?)?;
    /// let request = target.request(&thread, 0, &[])?;
    /// assert!(request.headers.get("Authorization").is_none());
    ///
    /// let signed = target.signed(Secret::new("a-token".to_owned()))?;
    /// let request = signed.request(&thread, 0, &[])?;
    /// assert!(request.headers.get("Authorization").is_some());
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] and [`Kind::BadPlace`] as
    /// [`teams_bot`](Self::teams_bot).
    pub fn teams_bot_unsigned(service: &str, conversation: &str) -> Result<Self, Error> {
        let service = base(service, Vendor::Teams)?;
        Self::api(Vendor::Teams, &service, None, conversation, printable)
    }

    /// The same target, each request carrying `token` in place of the one
    /// it carried, or of none: a bot that was not signed in, a token that
    /// ran out and was asked for again. Everything else the target was
    /// told is kept, so a thread it cut is one it sends.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a webhook, whose URL is its credential;
    /// [`Kind::BadToken`] as [`slack`](Self::slack).
    pub fn signed(self, token: Secret<String>) -> Result<Self, Error> {
        let vendor = self.vendor;
        // A webhook takes no token, whatever is given as one.
        let way = match (self.way, carried(token, vendor)) {
            (Way::Webhook { .. }, _) => return Err(Error::of(Kind::Unsupported, vendor)),
            (_, Err(refused)) => return Err(refused),
            (Way::Api { base, place, .. }, Ok(token)) => Way::Api {
                base,
                token: Some(token),
                place,
            },
            (Way::Server { base, .. }, Ok(token)) => Way::Server { base, token },
            (Way::Topic { base, topic, .. }, Ok(token)) => Way::Topic {
                base,
                topic,
                token: Some(token),
            },
        };
        Ok(Self { way, ..self })
    }

    /// Whether every request it writes carries the credential its vendor
    /// asks for: any target but a bot that is
    /// [not signed in](Self::teams_bot_unsigned).
    #[must_use]
    pub const fn is_signed(&self) -> bool {
        !matches!(self.way, Way::Api { token: None, .. })
    }

    /// The topic `topic` on the ntfy server at `server`, such as
    /// `https://ntfy.sh`, published to as JSON, with the access token
    /// `token` where the topic is guarded by one
    /// (<https://docs.ntfy.sh/publish/#publish-as-json>). A message after
    /// the first is a notice of its own after it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `server` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadPlace`] where
    /// `topic` is not 1 to [`MOST_NTFY_TOPIC_BYTES`] ASCII letters, digits,
    /// `-` and `_`; [`Kind::BadToken`] as [`slack`](Self::slack).
    pub fn ntfy(
        server: &str,
        topic: Secret<String>,
        token: Option<Secret<String>>,
    ) -> Result<Self, Error> {
        let base = base(server, Vendor::Ntfy)?;
        let named = (1..=MOST_NTFY_TOPIC_BYTES).contains(&topic.expose().len())
            && topic
                .expose()
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        if !named {
            return Err(Error::of(Kind::BadPlace, Vendor::Ntfy));
        }
        let token = token
            .map(|token| carried(token, Vendor::Ntfy))
            .transpose()?;
        Ok(Self::reached(
            Vendor::Ntfy,
            Way::Topic { base, topic, token },
        ))
    }

    /// The Gotify server at `server`, posted to as the application whose
    /// token is `token`, through its `/message`
    /// (<https://gotify.net/docs/pushmsg>). A message after the first is a
    /// notice of its own after it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `server` is no base, as
    /// [`matrix`](Self::matrix) refuses one; [`Kind::BadToken`] as
    /// [`slack`](Self::slack).
    pub fn gotify(server: &str, token: Secret<String>) -> Result<Self, Error> {
        let base = base(server, Vendor::Gotify)?;
        let token = carried(token, Vendor::Gotify)?;
        Ok(Self::reached(Vendor::Gotify, Way::Server { base, token }))
    }

    /// The same target, each notice of the priority `level`: on ntfy 1, the
    /// least, to 5, the most urgent, and 3 where none is given
    /// (<https://docs.ntfy.sh/publish/#message-priority>); on Gotify 0 to
    /// 10, and the application's own where none is given
    /// (<https://gotify.net/docs/pushmsg>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadPriority`] where `level` is not one the vendor takes;
    /// [`Kind::Unsupported`] for a vendor that orders no notices.
    pub fn priority(self, level: u8) -> Result<Self, Error> {
        let levels = match self.vendor {
            Vendor::Ntfy => 1..=5,
            Vendor::Gotify => 0..=10,
            vendor => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        if !levels.contains(&level) {
            return Err(Error::of(Kind::BadPriority, self.vendor));
        }
        Ok(Self {
            priority: Some(level),
            ..self
        })
    }

    /// The same target, its API at `base`: Slack's or Discord's somewhere
    /// else, such as a server on this machine that stands in for it in a
    /// test, or another homeserver or server.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no base, as [`matrix`](Self::matrix)
    /// refuses one; [`Kind::Unsupported`] for a webhook, whose URL is whole.
    pub fn at(self, base_url: &str) -> Result<Self, Error> {
        let vendor = self.vendor;
        let way = match self.way {
            Way::Webhook { .. } => return Err(Error::of(Kind::Unsupported, vendor)),
            Way::Api { token, place, .. } => Way::Api {
                base: base(base_url, vendor)?,
                token,
                place,
            },
            Way::Server { token, .. } => Way::Server {
                base: base(base_url, vendor)?,
                token,
            },
            Way::Topic { topic, token, .. } => Way::Topic {
                base: base(base_url, vendor)?,
                topic,
                token,
            },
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
    /// into that thread and opens none.
    pub fn forum(self) -> Result<Self, Error> {
        let threaded = matches!(
            &self.way,
            Way::Webhook { url: Some(url) } if crate::answer::names_thread(url.expose())
        );
        if self.vendor != Vendor::Discord || threaded {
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
        if self.vendor != Vendor::Slack || !matches!(self.way, Way::Api { .. }) {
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
    /// `name` and `.marker`, and a link's fragment, `name`, `-` and the
    /// marker. An application gives a name of its own, so that it finds
    /// its posts and no other's.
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

    /// Whether it is reached through an incoming webhook.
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

    /// The limits each message is held to.
    #[must_use]
    pub const fn held_to(&self) -> Limits {
        self.limits
    }

    /// The `User-Agent` its requests name, where they name one.
    pub(crate) fn agent(&self) -> Option<&str> {
        match (&self.agent, self.vendor, &self.way) {
            (Some(agent), _, _) => Some(agent),
            (None, Vendor::Discord, Way::Api { .. }) => Some(DISCORD_AGENT),
            _ => None,
        }
    }
}

/// `token` checked as one a header carries as it is written, which
/// `vendor` takes it in.
///
/// # Errors
///
/// [`Kind::BadToken`] where it is not.
fn carried(token: Secret<String>, vendor: Vendor) -> Result<Credential, Error> {
    Credential::new(token).map_err(|_| Error::of(Kind::BadToken, vendor))
}

/// `text` as the base of an API of `vendor`, with no `/` at its end.
pub(crate) fn base(text: &str, vendor: Vendor) -> Result<String, Error> {
    let base = Base::new(text, Plain::Loopback).map_err(|_| Error::of(Kind::BadUrl, vendor))?;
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

#[cfg(test)]
mod tests;
