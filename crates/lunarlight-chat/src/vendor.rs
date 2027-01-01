//! The vendors a post goes to, their markup, and the limits each documents.

use std::fmt;

use lunarlight_lines::Measure;
use lunarlight_markdown::chat::{Escape, Fences, Heading, Links, Profile};

/// The most characters of a Slack header block's text, where the title is
/// written (<https://docs.slack.dev/reference/block-kit/blocks/header-block/>).
pub const MOST_SLACK_TITLE_CHARS: usize = 150;
/// The most characters of a Slack section block's text, where each part of
/// the text and the link are written
/// (<https://docs.slack.dev/reference/block-kit/blocks/section-block/>).
pub const MOST_SLACK_SECTION_CHARS: usize = 3_000;
/// The most characters of the text of a Slack message that has no blocks:
/// Slack may split a longer one into several messages of about this many
/// (<https://docs.slack.dev/reference/methods/chat.postMessage/>,
/// "Truncating content").
pub const MOST_SLACK_TEXT_CHARS: usize = 4_000;
/// The most blocks of one Slack message
/// (<https://docs.slack.dev/reference/block-kit/blocks/>). A message
/// written here holds three at most: the title, a part and the link.
pub const MOST_SLACK_BLOCKS: usize = 50;
/// The most characters of a Discord embed's title
/// (<https://discord.com/developers/docs/resources/message#embed-object-embed-limits>).
pub const MOST_DISCORD_TITLE_CHARS: usize = 256;
/// The most characters of a Discord embed's description, where the first
/// part of the text is written (same page).
pub const MOST_DISCORD_DESCRIPTION_CHARS: usize = 4_096;
/// The most characters of a Discord embed's title and description
/// together, the most the embeds of one message hold (same page).
pub const MOST_DISCORD_EMBED_CHARS: usize = 6_000;
/// The most characters of a Discord message's content, where each part
/// after the first is written
/// (<https://discord.com/developers/docs/resources/message#create-message>).
pub const MOST_DISCORD_CONTENT_CHARS: usize = 2_000;
/// The most users, and the most roles, one Discord message pings: the
/// most ids its `allowed_mentions` names of each
/// (<https://discord.com/developers/docs/resources/message#allowed-mentions-object>).
/// A post that mentions more pings the rest in messages of their own.
pub const MOST_DISCORD_ALLOWED_MENTIONS: usize = 100;
/// The most characters of a Discord message's `nonce`, by which a bot's
/// message sent twice is taken once (same page).
pub const MOST_DISCORD_NONCE_CHARS: usize = 25;
/// The most characters of a Discord thread's name, which a forum post is
/// named by: its title, shortened where it is longer
/// (<https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel>).
pub const MOST_DISCORD_THREAD_NAME_CHARS: usize = 100;
/// The most bytes of a title written on a card for Microsoft Teams: room
/// beside the text within [`MOST_TEAMS_BYTES`].
pub const MOST_TEAMS_TITLE_BYTES: usize = 1_000;
/// The most bytes of a message to a Teams Workflows webhook: 28 KB, read as
/// 28,000 bytes, the smaller reading
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/webhooks-and-connectors/how-to/add-incoming-webhook>).
/// The request's body is measured, as it is sent.
pub const MOST_TEAMS_BYTES: usize = 28_000;
/// The most bytes of a title written at the head of a Matrix message.
pub const MOST_MATRIX_TITLE_BYTES: usize = 256;
/// The most bytes of a Matrix message's content: an event is at most 65,536
/// bytes as the homeserver writes it, signatures and all
/// (<https://spec.matrix.org/latest/client-server-api/#size-limits>), and
/// 8,192 of them are left for what it writes around the content, which is
/// 57,344. A message carries its text twice, as its body and its HTML,
/// within it.
pub const MOST_MATRIX_CONTENT_BYTES: usize = 57_344;
/// The most of a Mastodon status's title, its first line, as Mastodon
/// counts a status.
pub const MOST_MASTODON_TITLE: usize = 100;
/// The most of a Mastodon status, its content warning with it, where a
/// server sets no other: what a reader sees as characters, each web address
/// counted as [`MASTODON_URL_LENGTH`] of them
/// (<https://docs.joinmastodon.org/methods/instance/#v2>,
/// `configuration.statuses.max_characters`).
pub const MOST_MASTODON_STATUS: usize = 500;
/// What Mastodon counts a web address in a status as, however long it is,
/// where a server sets no other (same page,
/// `configuration.statuses.characters_reserved_per_url`).
pub const MASTODON_URL_LENGTH: usize = 23;
/// The most bytes of an ntfy notice's message, where a server sets no
/// other: its `message-size-limit`, 4096 bytes, beyond which a server
/// keeps the message as an attachment, or refuses it where it keeps none
/// (<https://docs.ntfy.sh/config/#message-limits>).
pub const MOST_NTFY_MESSAGE_BYTES: usize = 4_096;
/// The most bytes of the title of a notice: an ntfy one, which may be 1 KB
/// long, a Gotify or an Apprise one or a plain webhook's, of which none
/// documents a bound. A phone shows a notice's title on a line or two,
/// so a longer one is shortened here rather than cut off there.
pub const MOST_NOTICE_TITLE_BYTES: usize = 256;

/// The most bytes of the tags of an ntfy notice, all of them together
/// (<https://docs.ntfy.sh/publish/#limitations>, "Title and tag size").
pub const MOST_NTFY_TAGS_BYTES: usize = 512;
/// The most bytes of the key an Apprise API keeps a configuration under
/// (<https://github.com/caronc/apprise-api#api-notes>).
pub const MOST_APPRISE_KEY_BYTES: usize = 128;
/// The most tags one notice through an Apprise API picks services by
/// (`apprise_api/api/views.py`, `TAG_SELECTION_MAX_ITEMS`).
pub const MOST_APPRISE_TAGS: usize = 256;
/// The most services one notice through an Apprise API names, as many as it
/// picks by tags: Apprise documents no bound.
pub const MOST_APPRISE_URLS: usize = 256;
/// The most bytes of the URLs of those services together. A server takes
/// 3 MB of JSON unless it is told otherwise
/// (<https://github.com/caronc/apprise-api#environment-variables>,
/// `APPRISE_UPLOAD_MAX_MEMORY_SIZE`), and the rest is the message's.
pub const MOST_APPRISE_URLS_BYTES: usize = 64 * 1024;

/// Where links to people and rooms point on Matrix, as this crate writes
/// one.
pub(crate) const MATRIX_TO: &str = "https://matrix.to/";

/// Every address whose links a Matrix client may show as a mention, so that
/// no link there is kept as one: [`MATRIX_TO`], and the same without TLS,
/// which a client that looks for the host alone takes too.
pub(crate) const MATRIX_MENTIONS: [&str; 2] = [MATRIX_TO, "http://matrix.to/"];

/// A chat a post goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Vendor {
    /// Slack, whose messages are Block Kit blocks in `mrkdwn`.
    Slack,
    /// Discord, whose first message is an embed and each later one text in
    /// its Markdown.
    Discord,
    /// Microsoft Teams, whose messages are Adaptive Cards.
    Teams,
    /// A Matrix room, whose messages carry HTML beside a plain body.
    Matrix,
    /// Mastodon, whose statuses are plain text.
    Mastodon,
    /// An ntfy topic, whose notices are plain text.
    Ntfy,
    /// A Gotify server, whose notices are Markdown.
    Gotify,
    /// An Apprise API, which passes each notice on to the services its
    /// configuration names.
    Apprise,
    /// A plain webhook, whatever takes a post as this crate's own JSON, or
    /// a body the caller writes.
    Webhook,
}

impl Vendor {
    /// The vendor's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Slack => "slack",
            Self::Discord => "discord",
            Self::Teams => "teams",
            Self::Matrix => "matrix",
            Self::Mastodon => "mastodon",
            Self::Ntfy => "ntfy",
            Self::Gotify => "gotify",
            Self::Apprise => "apprise",
            Self::Webhook => "webhook",
        }
    }

    /// How the vendor counts a title and a part of the text: Slack and
    /// Discord in characters, as their pages say; Teams, Matrix and ntfy
    /// in the bytes their limits are of, and Gotify, Apprise and a plain
    /// webhook, which have none, alike; Mastodon in what a reader sees as characters, as it counts a
    /// status (`app/validators/status_length_validator.rb`,
    /// `each_grapheme_cluster`).
    #[must_use]
    pub const fn measure(self) -> Measure {
        match self {
            Self::Slack | Self::Discord => Measure::Chars,
            Self::Teams
            | Self::Matrix
            | Self::Ntfy
            | Self::Gotify
            | Self::Apprise
            | Self::Webhook => Measure::Bytes,
            Self::Mastodon => Measure::Graphemes,
        }
    }

    /// The markup the vendor reads, as `lunarlight_markdown::chat` writes
    /// it, with no length of its own: the lengths are the target's.
    ///
    /// - Slack's `mrkdwn`: `&`, `<` and `>` as entities, a link as
    ///   `<url|text>`, a heading in strong text, `• ` before an item. It
    ///   breaks no sigil: Slack's mentions are written in angle brackets,
    ///   which are escaped, a section is sent `verbatim`, and Slack reads
    ///   no plain name in a message's `text` that does not ask it to with
    ///   `link_names`
    ///   (<https://docs.slack.dev/messaging/formatting-message-text>).
    /// - Discord's Markdown: punctuation behind backslashes, a link's
    ///   target after its text, headings of up to three `#`, code fenced
    ///   with its language.
    /// - Teams' card Markdown, as a card's text block reads it: punctuation
    ///   behind backslashes, a link under its own target, which Teams shows
    ///   as it is written, with a backslash only before a mark, as it shows
    ///   a backslash in a link's text, a heading in strong text, no struck
    ///   text and no code
    ///   (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-format>).
    /// - Matrix: plain text with HTML beside it, a link to `matrix.to`,
    ///   over HTTP too, which a client shows as a mention, kept as its text
    ///   alone.
    /// - Mastodon, ntfy and a plain webhook: plain text, each link's target spelled out. An
    ///   ntfy notice is not marked as Markdown, which not every client of
    ///   ntfy shows as such.
    /// - Gotify's Markdown, which its web page and its Android app show
    ///   (<https://gotify.net/docs/msgextras>, `client::display`):
    ///   punctuation behind backslashes, a link's target after its text,
    ///   headings of up to three `#`, code fenced with its language. One in
    ///   [plain text](crate::Target::plain_text) is written as ntfy's. An
    ///   Apprise API is sent the same, which it writes as each service
    ///   shows it, or passes on to one that reads Markdown; at
    ///   [an address](crate::Target::apprise_at) it is sent a text as it
    ///   stands, in no markup of this crate's.
    ///
    /// Every sigil, `@` and `#` among them, is broken from what follows on
    /// each of them but Slack, so that no text names a person or a channel.
    /// Each is a constant, so a caller that writes for one vendor in a way
    /// of its own starts from it:
    /// `const MINE: Profile = Vendor::Teams.profile()`.
    #[must_use]
    pub const fn profile(self) -> Profile<'static> {
        match self {
            Self::Slack => Profile::new(Escape::Entities, Links::Piped)
                .heading(Heading::Wrapped("*"))
                .emphasis("_")
                .strong("*")
                .strike("~")
                .fences(Fences::Bare)
                .bullet("\u{2022} ")
                .sigils(&[]),
            Self::Discord => Profile::new(Escape::Backslash, Links::Bracketed)
                .heading(Heading::Hashes(3))
                .emphasis("*")
                .strong("**")
                .strike("~~")
                .fences(Fences::Labelled),
            Self::Teams => Profile::new(Escape::Backslash, Links::Shown)
                .heading(Heading::Wrapped("**"))
                .emphasis("_")
                .strong("**")
                .targets_as_written(),
            Self::Matrix => Profile::new(Escape::Neutral, Links::Spelled)
                .html()
                .mentions(&MATRIX_MENTIONS),
            Self::Mastodon | Self::Ntfy | Self::Webhook => {
                Profile::new(Escape::Neutral, Links::Spelled)
            }
            Self::Gotify | Self::Apprise => Profile::new(Escape::Backslash, Links::Bracketed)
                .heading(Heading::Hashes(3))
                .emphasis("*")
                .strong("**")
                .fences(Fences::Labelled),
        }
    }

    /// The longest title the vendor takes, as [`measure`](Self::measure)
    /// counts it.
    pub(crate) const fn title(self) -> usize {
        match self {
            Self::Slack => MOST_SLACK_TITLE_CHARS,
            Self::Discord => MOST_DISCORD_TITLE_CHARS,
            Self::Teams => MOST_TEAMS_TITLE_BYTES,
            Self::Matrix => MOST_MATRIX_TITLE_BYTES,
            Self::Mastodon => MOST_MASTODON_TITLE,
            Self::Ntfy | Self::Gotify | Self::Apprise | Self::Webhook => MOST_NOTICE_TITLE_BYTES,
        }
    }

    /// The longest text of the first message, where the vendor bounds a
    /// field of its own: a Slack section, a Discord embed's description.
    pub(crate) const fn first(self) -> Option<usize> {
        match self {
            Self::Slack => Some(MOST_SLACK_SECTION_CHARS),
            Self::Discord => Some(MOST_DISCORD_DESCRIPTION_CHARS),
            Self::Teams
            | Self::Matrix
            | Self::Mastodon
            | Self::Ntfy
            | Self::Gotify
            | Self::Apprise
            | Self::Webhook => None,
        }
    }

    /// The longest text of each later message, where the vendor bounds a
    /// field of its own: a Slack section, a Discord message's content.
    pub(crate) const fn rest(self) -> Option<usize> {
        match self {
            Self::Slack => Some(MOST_SLACK_SECTION_CHARS),
            Self::Discord => Some(MOST_DISCORD_CONTENT_CHARS),
            Self::Teams
            | Self::Matrix
            | Self::Mastodon
            | Self::Ntfy
            | Self::Gotify
            | Self::Apprise
            | Self::Webhook => None,
        }
    }

    /// The most of a whole message, where the vendor bounds one: the bytes
    /// of a Teams request, of a Matrix event's content and of an ntfy
    /// notice's message, the characters of a Mastodon status as it counts
    /// them. Gotify and Apprise document no bound, and a plain webhook has
    /// none that is known.
    pub(crate) const fn message(self) -> Option<usize> {
        match self {
            Self::Slack | Self::Discord | Self::Gotify | Self::Apprise | Self::Webhook => None,
            Self::Teams => Some(MOST_TEAMS_BYTES),
            Self::Matrix => Some(MOST_MATRIX_CONTENT_BYTES),
            Self::Mastodon => Some(MOST_MASTODON_STATUS),
            Self::Ntfy => Some(MOST_NTFY_MESSAGE_BYTES),
        }
    }
}

/// The vendor as its own pages name it.
impl fmt::Display for Vendor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Slack => "Slack",
            Self::Discord => "Discord",
            Self::Teams => "Microsoft Teams",
            Self::Matrix => "Matrix",
            Self::Mastodon => "Mastodon",
            Self::Ntfy => "ntfy",
            Self::Gotify => "Gotify",
            Self::Apprise => "Apprise",
            Self::Webhook => "a webhook",
        })
    }
}

#[cfg(test)]
mod tests;
