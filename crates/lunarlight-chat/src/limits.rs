//! The bounds a post is cut to, the vendor's own unless the caller sets
//! others.

/// How many messages a post is cut into at most, where the caller sets no
/// other bound: a text longer than ten messages is not one a channel reads,
/// and a Markdown text a stranger wrote is not to flood it.
pub const MOST_PARTS: usize = 10;

/// The bounds a post is written within on a [`Target`](crate::Target).
///
/// Each bound is the vendor's own, as [`Vendor`](crate::Vendor) documents
/// it, until it is set here: vendors change their limits, and a caller
/// that learns of a change sets the new one without waiting for this
/// crate. A bound is counted as the vendor counts it, as
/// [`Vendor::measure`](crate::Vendor::measure) says, and one the vendor
/// has none of is not held unless it is set.
///
/// ```
/// use lunarlight_chat::Limits;
///
/// let limits = Limits::new().rest(1_500).parts(3);
/// assert_eq!(limits.most_rest(), Some(1_500));
/// assert_eq!(limits.most_first(), None);
/// assert_eq!(limits.most_parts(), 3);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    title: Option<usize>,
    first: Option<usize>,
    rest: Option<usize>,
    message: Option<usize>,
    parts: usize,
    mentions: usize,
    markdown: lunarlight_markdown::Limits,
    lenient: bool,
}

impl Limits {
    /// The vendor's own bounds, [`MOST_PARTS`] messages at most,
    /// [`MOST_MENTIONS`](crate::MOST_MENTIONS) mentions at most, and the
    /// Markdown read within `lunarlight_markdown`'s own limits.
    #[must_use]
    pub fn new() -> Self {
        Self {
            title: None,
            first: None,
            rest: None,
            message: None,
            parts: MOST_PARTS,
            mentions: crate::mention::MOST_MENTIONS,
            markdown: lunarlight_markdown::Limits::default(),
            lenient: false,
        }
    }

    /// With the title at most `most` long; a longer one is shortened.
    #[must_use]
    pub const fn title(self, most: usize) -> Self {
        Self {
            title: Some(most),
            ..self
        }
    }

    /// With the text of the first message at most `most` long: on Slack, a
    /// section's; on Discord, its embed's description; elsewhere, the text
    /// itself.
    #[must_use]
    pub const fn first(self, most: usize) -> Self {
        Self {
            first: Some(most),
            ..self
        }
    }

    /// With the text of each later message at most `most` long: on Slack,
    /// a section's, the link's in the first message among them; on
    /// Discord, a message's content; elsewhere, the text itself.
    #[must_use]
    pub const fn rest(self, most: usize) -> Self {
        Self {
            rest: Some(most),
            ..self
        }
    }

    /// With each whole message at most `most` long: the bytes of the
    /// request for Slack, Discord, a Teams webhook and Gotify, its bytes as
    /// UTF-16 for a Teams bot, of the event's content for Matrix, of the
    /// notice's message for ntfy, and a status as Mastodon counts it, its
    /// content warning with it.
    #[must_use]
    pub const fn message(self, most: usize) -> Self {
        Self {
            message: Some(most),
            ..self
        }
    }

    /// With a post cut into at most `most` messages.
    #[must_use]
    pub const fn parts(self, most: usize) -> Self {
        Self {
            parts: most,
            ..self
        }
    }

    /// With a post naming at most `most` mentions. The first message pings
    /// as many as its room holds beside its text, and the rest are pinged
    /// in messages of their own after it, each counted among the
    /// [`parts`](Self::parts).
    #[must_use]
    pub const fn mentions(self, most: usize) -> Self {
        Self {
            mentions: most,
            ..self
        }
    }

    /// With the Markdown read within `limits`, its bytes and its depth.
    #[must_use]
    pub const fn markdown(self, limits: lunarlight_markdown::Limits) -> Self {
        Self {
            markdown: limits,
            ..self
        }
    }

    /// With the text posted however it reads, for a caller that has to
    /// send it: a piece no message holds whole, a code block or a line, is
    /// cut where it has to be, and a Markdown text that is not read, too
    /// deep or too large, is posted as itself, its markup shown, and cut as
    /// text; [`Thread::literal`](crate::Thread::literal) says why. The
    /// title, the link, the mentions and a footer are never cut, so a post
    /// whose message has no room for them is refused all the same.
    ///
    /// Slack's mrkdwn has no escape, so a text Slack is sent as itself
    /// is sent as it is written, and Slack may still show `*b*` in it bold
    /// (<https://docs.slack.dev/messaging/formatting-message-text>);
    /// every other vendor's is escaped and shows its markup.
    #[must_use]
    pub const fn lenient(self) -> Self {
        Self {
            lenient: true,
            ..self
        }
    }

    /// The longest title, where it is set.
    #[must_use]
    pub const fn most_title(self) -> Option<usize> {
        self.title
    }

    /// The longest text of the first message, where it is set.
    #[must_use]
    pub const fn most_first(self) -> Option<usize> {
        self.first
    }

    /// The longest text of each later message, where it is set.
    #[must_use]
    pub const fn most_rest(self) -> Option<usize> {
        self.rest
    }

    /// The most of a whole message, where it is set.
    #[must_use]
    pub const fn most_message(self) -> Option<usize> {
        self.message
    }

    /// The most messages a post is cut into.
    #[must_use]
    pub const fn most_parts(self) -> usize {
        self.parts
    }

    /// The most mentions a post names:
    /// [`MOST_MENTIONS`](crate::MOST_MENTIONS) unless it is set.
    #[must_use]
    pub const fn most_mentions(self) -> usize {
        self.mentions
    }

    /// Whether the text is posted however it reads, as
    /// [`lenient`](Self::lenient) says.
    #[must_use]
    pub const fn is_lenient(self) -> bool {
        self.lenient
    }

    /// The limits the Markdown is read within.
    #[must_use]
    pub const fn markdown_limits(self) -> lunarlight_markdown::Limits {
        self.markdown
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}
