//! The vendors a post goes to, their markup, and the limits each documents.

use std::fmt;

use lunarlight_markdown::chat::{Escape, Fences, Heading, Links, Measure, Profile};

/// The most characters of a Slack header block's text, where the title is
/// written (<https://docs.slack.dev/reference/block-kit/blocks/header-block/>).
pub const MOST_SLACK_TITLE_CHARS: usize = 150;
/// The most characters of a Slack section block's text, where each part of
/// the text and the link are written
/// (<https://docs.slack.dev/reference/block-kit/blocks/section-block/>).
pub const MOST_SLACK_SECTION_CHARS: usize = 3_000;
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
/// The most characters of a Discord message's `nonce`, by which a bot's
/// message sent twice is taken once (same page).
pub const MOST_DISCORD_NONCE_CHARS: usize = 25;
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

/// Where links to people and rooms point on Matrix, which a client shows
/// as a mention, so that no link there is kept as one.
pub(crate) const MATRIX_TO: &str = "https://matrix.to/";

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
        }
    }

    /// How the vendor counts a title and a part of the text: Slack and
    /// Discord in characters, as their pages say; Teams and Matrix in the
    /// bytes their limits are of; Mastodon in what a reader sees as
    /// characters, as it counts a status
    /// (`app/validators/status_length_validator.rb`, `each_grapheme_cluster`).
    #[must_use]
    pub const fn measure(self) -> Measure {
        match self {
            Self::Slack | Self::Discord => Measure::Chars,
            Self::Teams | Self::Matrix => Measure::Bytes,
            Self::Mastodon => Measure::Graphemes,
        }
    }

    /// The markup the vendor reads, as `lunarlight_markdown::chat` writes
    /// it, with no length of its own: the lengths are the target's.
    ///
    /// - Slack's `mrkdwn`: `&`, `<` and `>` as entities, a link as
    ///   `<url|text>`, a heading in strong text, `• ` before an item.
    /// - Discord's Markdown: punctuation behind backslashes, a link's
    ///   target after its text, headings of up to three `#`, code fenced
    ///   with its language.
    /// - Teams' card Markdown, as a card's text block reads it: punctuation
    ///   behind backslashes, a link under its own target, a heading in
    ///   strong text, no struck text and no code
    ///   (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-format>).
    /// - Matrix: plain text with HTML beside it, a link to `matrix.to`,
    ///   which a client shows as a mention, kept as its text alone.
    /// - Mastodon: plain text, each link's target spelled out.
    ///
    /// Every sigil, `@` and `#` among them, is broken from what follows on
    /// each of them, so that no text names a person or a channel.
    #[must_use]
    pub fn profile(self) -> Profile {
        match self {
            Self::Slack => Profile::new(Escape::Entities, Links::Piped)
                .heading(Heading::Wrapped("*".to_owned()))
                .emphasis("_")
                .strong("*")
                .strike("~")
                .fences(Fences::Bare)
                .bullet("\u{2022} "),
            Self::Discord => Profile::new(Escape::Backslash, Links::Bracketed)
                .heading(Heading::Hashes(3))
                .emphasis("*")
                .strong("**")
                .strike("~~")
                .fences(Fences::Labelled),
            Self::Teams => Profile::new(Escape::Backslash, Links::Shown)
                .heading(Heading::Wrapped("**".to_owned()))
                .emphasis("_")
                .strong("**"),
            Self::Matrix => Profile::new(Escape::Neutral, Links::Spelled)
                .html()
                .mentions(MATRIX_TO),
            Self::Mastodon => Profile::new(Escape::Neutral, Links::Spelled),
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
        }
    }

    /// The longest text of the first message, where the vendor bounds a
    /// field of its own: a Slack section, a Discord embed's description.
    pub(crate) const fn first(self) -> Option<usize> {
        match self {
            Self::Slack => Some(MOST_SLACK_SECTION_CHARS),
            Self::Discord => Some(MOST_DISCORD_DESCRIPTION_CHARS),
            Self::Teams | Self::Matrix | Self::Mastodon => None,
        }
    }

    /// The longest text of each later message, where the vendor bounds a
    /// field of its own: a Slack section, a Discord message's content.
    pub(crate) const fn rest(self) -> Option<usize> {
        match self {
            Self::Slack => Some(MOST_SLACK_SECTION_CHARS),
            Self::Discord => Some(MOST_DISCORD_CONTENT_CHARS),
            Self::Teams | Self::Matrix | Self::Mastodon => None,
        }
    }

    /// The most of a whole message, where the vendor bounds one: the bytes
    /// of a Teams request, of a Matrix event's content, the characters of
    /// a Mastodon status as it counts them.
    pub(crate) const fn message(self) -> Option<usize> {
        match self {
            Self::Slack | Self::Discord => None,
            Self::Teams => Some(MOST_TEAMS_BYTES),
            Self::Matrix => Some(MOST_MATRIX_CONTENT_BYTES),
            Self::Mastodon => Some(MOST_MASTODON_STATUS),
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
        })
    }
}

#[cfg(test)]
mod tests;
