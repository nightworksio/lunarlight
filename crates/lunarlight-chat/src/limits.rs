//! The bounds a post is cut to, the vendor's own unless the caller sets
//! others.

/// How many messages a post is cut into at most, where the caller sets no
/// other bound: a text longer than ten messages is not one a channel reads,
/// and a Markdown text a stranger wrote is not to flood it.
pub const MOST_PARTS: usize = 10;

/// How many messages an answer to a command or a press is cut into at
/// most, where the caller sets no other bound: the five a Slack response
/// URL takes.
pub const ANSWER_PARTS: usize = 5;
/// The most messages of one answer a caller's limits allow. A member gives
/// a command and the application answers it, so what a member asks for is
/// what fills the room, and past this many messages no answer is read.
pub const MOST_ANSWER_PARTS: usize = 50;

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
///
/// A chat that shows a message naming many people badly is sent a first
/// message that names few, and the rest named after it:
///
/// ```
/// use lunarlight_chat::{Limits, Mention, Post, Target};
/// use lunarlight_secret::Secret;
///
/// let target = Target::slack_webhook(Secret::new(
///     "https://hooks.slack.com/services/x".to_owned(),
/// ))?
/// .limits(Limits::new().first_mentions(1).rest_mentions(2));
/// let post = Post::new("Deploy", "It is out.")?
///     .mention(Mention::user("U0123ABCD"))
///     .mention(Mention::user("U0123ABCE"))
///     .mention(Mention::user("U0123ABCF"))
///     .mention(Mention::user("U0123ABCG"));
/// let thread = target.cut(&post)?;
/// let pinged: Vec<usize> = (0..thread.len())
///     .map(|index| thread.mentioned(index).len())
///     .collect();
/// assert_eq!(pinged, [1, 2, 1]);
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    title: Option<usize>,
    first: Option<usize>,
    rest: Option<usize>,
    message: Option<usize>,
    parts: usize,
    answer_parts: usize,
    mentions: usize,
    first_mentions: Option<usize>,
    rest_mentions: Option<usize>,
    markdown: lunarlight_markdown::Limits,
    lenient: bool,
}

impl Limits {
    /// The vendor's own bounds, [`MOST_PARTS`] messages at most, an answer
    /// of [`ANSWER_PARTS`] at most,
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
            answer_parts: ANSWER_PARTS,
            mentions: crate::mention::MOST_MENTIONS,
            first_mentions: None,
            rest_mentions: None,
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
    /// request for any but those named here, its bytes as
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

    /// With an answer to a command or a press of at most `most` messages,
    /// [`ANSWER_PARTS`] where it is not set, and [`MOST_ANSWER_PARTS`]
    /// where `most` is more.
    ///
    /// Slack closes a response URL after its fifth answer, so an answer to
    /// Slack is held to [`MOST_SLACK_ANSWERS`](crate::MOST_SLACK_ANSWERS)
    /// whatever is set here. Discord takes five messages after the first
    /// of an app its user installed and its server did not, and names no
    /// bound of any other app's
    /// (<https://discord.com/developers/docs/interactions/receiving-and-responding#create-followup-message>).
    #[must_use]
    pub const fn answer_parts(self, most: usize) -> Self {
        Self {
            answer_parts: match most {
                0..=MOST_ANSWER_PARTS => most,
                _ => MOST_ANSWER_PARTS,
            },
            ..self
        }
    }

    /// With a post naming at most `most` mentions. The first message pings
    /// as many as its room holds beside its text, or as
    /// [`first_mentions`](Self::first_mentions) says, and the rest are
    /// pinged in messages of their own after it, each counted among the
    /// [`parts`](Self::parts).
    #[must_use]
    pub const fn mentions(self, most: usize) -> Self {
        Self {
            mentions: most,
            ..self
        }
    }

    /// With the first message pinging at most `most` of the post's
    /// mentions, however many its room holds: a chat that shows a message
    /// naming many people badly, or not at all, is sent a first message
    /// that names few. The mentions after those are pinged in messages of
    /// their own, in order, and none is dropped. With `0`, the first
    /// message pings no one.
    ///
    /// A [`single`](crate::Target::single) target has no later message,
    /// so a post naming more than `most` is refused there.
    #[must_use]
    pub const fn first_mentions(self, most: usize) -> Self {
        Self {
            first_mentions: Some(most),
            ..self
        }
    }

    /// With each message of mentions alone pinging at most `most` of
    /// them, however many its room holds. With `0`, no message is of
    /// mentions alone, so a post is refused where its first message does
    /// not ping everyone it names.
    #[must_use]
    pub const fn rest_mentions(self, most: usize) -> Self {
        Self {
            rest_mentions: Some(most),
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

    /// The most messages of an answer to a command or a press:
    /// [`ANSWER_PARTS`] unless it is set.
    #[must_use]
    pub const fn most_answer_parts(self) -> usize {
        self.answer_parts
    }

    /// The most mentions a post names:
    /// [`MOST_MENTIONS`](crate::MOST_MENTIONS) unless it is set.
    #[must_use]
    pub const fn most_mentions(self) -> usize {
        self.mentions
    }

    /// The most mentions the first message pings, where it is set.
    #[must_use]
    pub const fn most_first_mentions(self) -> Option<usize> {
        self.first_mentions
    }

    /// The most mentions a message of mentions alone pings, where it is
    /// set.
    #[must_use]
    pub const fn most_rest_mentions(self) -> Option<usize> {
        self.rest_mentions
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
