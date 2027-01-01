//! Why a post was not cut or its request not written, or the vendor's
//! answer says the message was not posted.

use std::fmt;

use lunarlight_http::{Credential, ServiceAnswer};
use lunarlight_said::{Decimal, Message, Said, Says};
use lunarlight_withheld::Quoted;

use crate::messages;
use crate::vendor::Vendor;

/// What went wrong, before a request was sent or in what the vendor
/// answered.
///
/// None of them holds what was refused: a URL, a token and the vendor's
/// words are the caller's or the vendor's, so an error names its kind, the
/// vendor, the status, the vendor's own code for the refusal and the wait
/// it asked for, and holds what the vendor said only as an excerpt with
/// every credential withheld, apart from what it prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The post's title is nothing but white space.
    NoTitle,
    /// The post's link is not a web address written as one.
    BadLink,
    /// A webhook's URL or an API's base is not `https`, or plain `http` to
    /// this machine, or has a login or a fragment.
    BadUrl,
    /// A channel, a room or a topic is not one the vendor names: empty,
    /// longer than [`MOST_PLACE_BYTES`](crate::MOST_PLACE_BYTES) or, for an
    /// ntfy topic, [`MOST_NTFY_TOPIC_BYTES`](crate::MOST_NTFY_TOPIC_BYTES),
    /// or not written as the vendor writes its ids; or a service an Apprise
    /// API is told to notify is not one URL.
    BadPlace,
    /// A token holds a byte that is not printable ASCII or a space, or a
    /// space at an end, or is empty: its header cannot carry it as it is
    /// written, so it is refused when it is given.
    BadToken,
    /// A language is not one Mastodon lists, as
    /// [`MASTODON_LANGUAGES`](crate::MASTODON_LANGUAGES) writes it, or, for a
    /// server with a list of its own, is not written as a language tag is.
    BadLanguage,
    /// A priority is not one the vendor takes.
    BadPriority,
    /// A notice's tag is not one the vendor reads as it is written, or its
    /// tags are more than the vendor takes.
    BadTag,
    /// A post's marker, or the name a target marks posts under, is not
    /// written as one is, or a status whose last link is vouched for ends
    /// with none that carries one.
    BadMarker,
    /// A command's prefix is not one word a member writes.
    BadCommand,
    /// An id of an earlier message is not one the vendor gives, or an id
    /// of a Discord application, server, member or role is not written as
    /// Discord writes one; or an id or a key a request's path would name
    /// is `.` or `..`, which a path reads as a step.
    BadId,
    /// The target cannot do what is asked of it: a base set for a webhook,
    /// whose URL is whole, or a thread cut for another vendor.
    Unsupported,
    /// A mention is not written as the vendor writes one, or names what
    /// the vendor mentions none of: a role on Matrix or Teams, anyone on
    /// any but those, Slack and Discord.
    BadMention,
    /// A post names more than [`MOST_MENTIONS`](crate::MOST_MENTIONS)
    /// mentions.
    TooManyMentions,
    /// The Markdown cannot be read: [`Error::markdown`] says why.
    Markdown,
    /// A piece of the post that is never cut, a grapheme, a link, the
    /// title or the content warning, is longer than a message may be.
    /// [`Error::sizes`] says how long what does not fit is and how long it
    /// may be, where it is not a piece of the text itself.
    TooNarrow,
    /// The post is cut into more messages than the limits allow.
    TooManyParts,
    /// No message of the thread has the index asked for.
    NoPart,
    /// A message after the first is asked for, and the id of an earlier
    /// message it is a reply to is not given; or a thread is acted on, and
    /// the message names none.
    Unthreaded,
    /// A Matrix message is asked for and the post has no key, from which
    /// its transaction id is drawn, or two messages of an answer are to be
    /// sent under one.
    NoKey,
    /// The target holds no token, and what is asked of it needs one: it is
    /// [`signed`](crate::Target::signed) with one first. It is told apart
    /// from [`Unsupported`](Self::Unsupported), which no token changes.
    NoToken,
    /// The vendor refused for its rate limit.
    RateLimited,
    /// The vendor did not take the credential, or the credential may not
    /// post where it is asked to.
    AuthFailed,
    /// The webhook, or the channel it posts to, is gone: it was removed,
    /// turned off or archived, and every post to it is refused until
    /// another is given.
    Gone,
    /// The vendor answered that the message is larger than it takes.
    TooLarge,
    /// The vendor answered that it is down or failed on its side.
    Down,
    /// The vendor refused the request.
    Refused,
    /// A delivery is not vouched for as its service vouches for one: it
    /// was verified under another scheme, or its token vouches for another
    /// service than it names. Nothing it says is read.
    Unvouched,
    /// A delivery is not what its service sends in: not its form or its
    /// JSON, or naming no place, member or answer of the service's own.
    Unread,
    /// A button is not one the vendor shows: its label, its link, its id,
    /// its value or a part of the dialog that confirms it is empty, longer
    /// than the vendor takes, or not written as the vendor writes one.
    BadButton,
    /// A message carries more buttons than its vendor shows.
    TooManyButtons,
    /// A name is not one the vendor takes: a thread's, a command's, an
    /// option's or a role's, empty, longer than the vendor takes, or not
    /// written as the vendor writes one; or a command's or an option's
    /// description is not, or one name is given twice where each is one's
    /// own; or a choice's value is not of the type its option takes.
    BadName,
    /// An answer offers more choices than its vendor shows, or a command
    /// takes more options, or an application more commands, than Discord
    /// registers.
    TooManyChoices,
    /// A profile a post is cut with does not keep what the vendor's own
    /// keeps: it escapes text, writes links, shows a link's target or
    /// writes HTML otherwise, leaves a sigil whole, or a mention's link
    /// a link, that the vendor's breaks or keeps as text, fences code the
    /// vendor's escapes, or writes a mark, a bullet, a task's mark or a
    /// rule that could mention anyone or link, as
    /// `lunarlight_markdown::chat::Profile::held_to` refuses it.
    BadProfile,
    /// A body a caller wrote is not JSON, nests too deep, has a key twice
    /// in an object, begins with a byte order mark or is longer than
    /// [`MOST_PAYLOAD_BYTES`](crate::MOST_PAYLOAD_BYTES), of which
    /// [`Error::sizes`] says by how much.
    BadPayload,
    /// The reason an act is done for is not one its vendor keeps: blank,
    /// longer than it takes, or with a control character.
    BadReason,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoTitle => "no_title",
            Self::BadLink => "bad_link",
            Self::BadUrl => "bad_url",
            Self::BadPlace => "bad_place",
            Self::BadToken => "bad_token",
            Self::BadLanguage => "bad_language",
            Self::BadPriority => "bad_priority",
            Self::BadTag => "bad_tag",
            Self::BadMarker => "bad_marker",
            Self::BadCommand => "bad_command",
            Self::BadId => "bad_id",
            Self::Unsupported => "unsupported",
            Self::BadMention => "bad_mention",
            Self::TooManyMentions => "too_many_mentions",
            Self::Markdown => "markdown",
            Self::TooNarrow => "too_narrow",
            Self::TooManyParts => "too_many_parts",
            Self::NoPart => "no_part",
            Self::Unthreaded => "unthreaded",
            Self::NoKey => "no_key",
            Self::NoToken => "no_token",
            Self::RateLimited => "rate_limited",
            Self::AuthFailed => "auth_failed",
            Self::Gone => "gone",
            Self::TooLarge => "too_large",
            Self::Down => "down",
            Self::Refused => "refused",
            Self::Unvouched => "unvouched",
            Self::Unread => "unread",
            Self::BadButton => "bad_button",
            Self::TooManyButtons => "too_many_buttons",
            Self::BadName => "bad_name",
            Self::TooManyChoices => "too_many_choices",
            Self::BadProfile => "bad_profile",
            Self::BadPayload => "bad_payload",
            Self::BadReason => "bad_reason",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::NoTitle => messages::reason_no_title(),
            Self::BadLink => messages::reason_bad_link(),
            Self::BadUrl => messages::reason_bad_url(),
            Self::BadPlace => messages::reason_bad_place(),
            Self::BadToken => Credential::refused(),
            Self::BadLanguage => messages::reason_bad_language(),
            Self::BadPriority => messages::reason_bad_priority(),
            Self::BadTag => messages::reason_bad_tag(),
            Self::BadMarker => messages::reason_bad_marker(),
            Self::BadCommand => messages::reason_bad_command(),
            Self::BadId => messages::reason_bad_id(),
            Self::Unsupported => messages::reason_unsupported(),
            Self::BadMention => messages::reason_bad_mention(),
            Self::TooManyMentions => messages::reason_too_many_mentions(),
            Self::Markdown => messages::reason_markdown(),
            Self::TooNarrow => messages::reason_too_narrow(),
            Self::TooManyParts => messages::reason_too_many_parts(),
            Self::NoPart => messages::reason_no_part(),
            Self::Unthreaded => messages::reason_unthreaded(),
            Self::NoKey => messages::reason_no_key(),
            Self::NoToken => messages::reason_no_token(),
            Self::RateLimited => messages::reason_rate_limited(),
            Self::AuthFailed => messages::reason_auth_failed(),
            Self::Gone => messages::reason_gone(),
            Self::TooLarge => messages::reason_too_large(),
            Self::Down => messages::reason_down(),
            Self::Refused => messages::reason_refused(),
            Self::Unvouched => messages::reason_unvouched(),
            Self::Unread => messages::reason_unread(),
            Self::BadButton => messages::reason_bad_button(),
            Self::TooManyButtons => messages::reason_too_many_buttons(),
            Self::BadName => messages::reason_bad_name(),
            Self::TooManyChoices => messages::reason_too_many_choices(),
            Self::BadProfile => messages::reason_bad_profile(),
            Self::BadPayload => messages::reason_bad_payload(),
            Self::BadReason => messages::reason_bad_reason(),
        }
    }
}

lunarlight_said::says!(Kind);

/// The vendor's own sentence for a refusal and the scopes it says are
/// needed, kept apart from the rest of an error: most errors hold neither,
/// and an error is returned by value from every call, so they are boxed
/// and an error stays small.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Words {
    message: Option<Quoted>,
    needed: Option<String>,
}

/// Why a post was not cut, its request not written, or the vendor's answer
/// did not take it: the kind, and what of the vendor's answer is part of
/// the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    vendor: Option<Vendor>,
    /// What the vendor answered: the status, its code, the wait it asked
    /// for and what its answer said, as every client of a service holds
    /// them.
    answered: ServiceAnswer,
    words: Option<Box<Words>>,
    markdown: Option<lunarlight_markdown::Kind>,
    sizes: Option<(usize, usize)>,
}

impl Error {
    /// An error of `kind`, of no vendor in particular.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            vendor: None,
            answered: ServiceAnswer::NONE,
            words: None,
            markdown: None,
            sizes: None,
        }
    }

    /// An error of `kind`, of `vendor`.
    pub(crate) fn of(kind: Kind, vendor: Vendor) -> Self {
        Self {
            vendor: Some(vendor),
            ..Self::new(kind)
        }
    }

    /// The error the Markdown of a post for `vendor` was refused with.
    pub(crate) fn unreadable(error: &lunarlight_markdown::Error, vendor: Vendor) -> Self {
        match error.reason() {
            lunarlight_markdown::Kind::TooNarrow { .. } => Self::of(Kind::TooNarrow, vendor),
            reason => Self {
                markdown: Some(reason),
                ..Self::of(Kind::Markdown, vendor)
            },
        }
    }

    /// The same error, `count` where `most` may be.
    pub(crate) fn sized(self, count: usize, most: usize) -> Self {
        Self {
            sizes: Some((count, most)),
            ..self
        }
    }

    /// The same error, the vendor having said why in `message`, and named
    /// the scopes the token lacks as `needed`.
    pub(crate) fn worded(self, message: Option<Quoted>, needed: Option<String>) -> Self {
        self.with_words(|words| {
            words.message = message;
            words.needed = needed;
        })
    }

    /// The same error, its words as `change` leaves them, and none kept
    /// where they say nothing.
    fn with_words(self, change: impl FnOnce(&mut Words)) -> Self {
        let mut words = self.words.map(|words| *words).unwrap_or_default();
        change(&mut words);
        Self {
            words: (words != Words::default()).then(|| Box::new(words)),
            ..self
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What went wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The vendor the post was for, where the error is of one.
    #[must_use]
    pub const fn vendor(&self) -> Option<Vendor> {
        self.vendor
    }

    /// The vendor's own sentence for why it refused, where its answer says
    /// one: Discord's `message`, the `error` of Matrix, Mastodon, ntfy and
    /// Apprise,
    /// the Bot Framework's `error.message` and Gotify's
    /// `errorDescription`. It is at most
    /// [`MOST_SAID`](lunarlight_http::call::MOST_SAID) characters, with
    /// every credential withheld, and a caller shows it to whoever set the
    /// target up, so that they read why in the vendor's words, such as
    /// Discord's `Missing Permissions`.
    ///
    /// It is not part of the error's `Display`, as [`said`](Self::said) is
    /// not.
    #[must_use]
    pub fn message(&self) -> Option<&Quoted> {
        self.words.as_ref()?.message.as_ref()
    }

    /// The scopes Slack says the token lacks, its `needed`, such as
    /// `chat:write`, where it named them in lower-case ASCII letters,
    /// digits, `:`, `.`, `_`, `,` and `-`, at most
    /// [`MOST_NEEDED_BYTES`](crate::MOST_NEEDED_BYTES) of them: what to
    /// grant the app so that the same request passes.
    #[must_use]
    pub fn needed(&self) -> Option<&str> {
        self.words.as_ref()?.needed.as_deref()
    }

    /// Why the Markdown was refused, where it was.
    #[must_use]
    pub const fn markdown(&self) -> Option<lunarlight_markdown::Kind> {
        self.markdown
    }

    /// The size that is the reason, and the most it may be: how many
    /// messages the post was cut into, how many mentions, buttons,
    /// choices, options or commands are given, or how long the address a
    /// link button opens or the id an action names is, and the most it
    /// may be.
    ///
    /// For [`Kind::BadPayload`], how many bytes a body too long is, and for
    /// [`Kind::BadReason`], how many characters a reason too long is. For
    /// [`Kind::TooNarrow`], how long what does not fit is and how long
    /// it may be, each as the vendor counts the bound it passes: a title
    /// that keeps no grapheme beside its `…`, a field of the vendor's own,
    /// such as a Slack section or a Discord message's content, or the
    /// whole message as it is sent. A caller shows both, so that whoever
    /// set the limits reads by how much. Nothing where a piece of the text
    /// itself, a grapheme, a link or a code block, is wider than the room
    /// it is left.
    #[must_use]
    pub const fn sizes(&self) -> Option<(usize, usize)> {
        self.sizes
    }

    /// Whether the same request may pass if it is sent again later: the
    /// vendor refused for its rate limit or failed on its side.
    #[must_use]
    pub const fn transient(&self) -> bool {
        matches!(self.kind, Kind::RateLimited | Kind::Down)
    }
}

impl Error {
    /// The vendor, the reason, then the status and the vendor's code, the
    /// scopes it said are needed, the wait it asked for and the sizes, where
    /// there are any; never what the vendor said, which
    /// [`message`](Self::message) and [`said`](Self::said) hold.
    fn told(&self) -> Message<'static> {
        let mut told = self.kind.message();
        if let Some(vendor) = self.vendor {
            told = match vendor {
                Vendor::Webhook => messages::part_webhook(&told).into_owned(),
                named => messages::part_vendor(&named.to_string(), &told).into_owned(),
            };
        }
        if let Some(markdown) = self.markdown {
            told = messages::part_markdown(&told, markdown.name()).into_owned();
        }
        told = match (self.answered.status(), self.answered.code()) {
            (Some(status), Some(code)) => {
                messages::part_status_code(&told, status, code).into_owned()
            }
            (Some(status), None) => messages::part_status(&told, status).into_owned(),
            _ => told,
        };
        if let Some(needed) = self.needed() {
            told = messages::part_needed(&told, needed).into_owned();
        }
        // A length of time in seconds is digits, a point and digits, which
        // every decimal is.
        if let Some(wait) = self.answered.retry_after()
            && let Some(seconds) = Decimal::written(&wait.as_secs_f64().to_string())
        {
            told = messages::part_wait(&told, seconds).into_owned();
        }
        if let Some((count, most)) = self.sizes {
            // A count is of what its kind names, and a length is in what
            // the vendor counts the bound in, which the error does not hold.
            let sized = match self.kind {
                Kind::TooManyMentions => messages::part_mentions(&told, count, most),
                Kind::TooManyParts => messages::part_messages(&told, count, most),
                Kind::TooManyButtons => messages::part_buttons(&told, count, most),
                _ => messages::part_sizes(&told, count, most),
            };
            told = sized.into_owned();
        }
        told
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.told(), f)
    }
}

/// What it says, in no language. An error's own [`said`](Error::said) is the
/// vendor's words, so this is asked for by the trait's name:
/// `Says::said(&error)`.
impl Says for Error {
    fn said(&self) -> Said<'_> {
        self.told().into()
    }
}

lunarlight_http::answers!(Error.answered:
    status,
    /// A vendor's own name for the refusal, such as Slack's
    /// `channel_not_found`, Discord's `10015` or Matrix's
    /// `M_LIMIT_EXCEEDED`, where it named one of ASCII letters, digits and
    /// `_`, of at most [`MOST_CODE`](crate::MOST_CODE) bytes.
    code,
    /// It is read in the answer's body where the vendor names a wait
    /// there, else by its `Retry-After` or its rate-limit fields. The wait
    /// is the vendor's word, with no ceiling: whoever waits decides how
    /// long is too long.
    retry_after,
    /// At most [`MOST_SAID`](lunarlight_http::call::MOST_SAID) characters
    /// of the vendor's answer, where it answered with a body that was
    /// read.
    ///
    /// It is not part of the error's `Display`: a vendor's words may repeat
    /// what it was sent, so a caller that logs them chooses to.
    said,
);

lunarlight_http::answers!(Error.answered where answered);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
