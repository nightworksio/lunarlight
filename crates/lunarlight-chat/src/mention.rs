//! The people and the groups a post names, each written as its vendor
//! writes a mention of one.
//!
//! A post mentions nobody unless it names them here. Its title and its
//! text, whoever wrote them, are written inert, so no `@` or `<@…>` in them
//! reaches anyone; a mention named here is written by this crate alone, in
//! the vendor's own form, and where the vendor is told whom a message may
//! ping, as Discord and Matrix are, it is told exactly these.

use std::collections::HashSet;

use lunarlight_http::idempotency::is_uuid;

use crate::error::{Error, Kind};
use crate::vendor::{MATRIX_TO, Vendor};

/// The most mentions a post names where its target's
/// [`Limits`](crate::Limits) set no other: as many as one Discord message
/// pings of users, or of roles, so that a post that names them all is a
/// burst of a message or two, not a flood.
pub const MOST_MENTIONS: usize = 100;

/// The most characters of the name a Teams mention shows.
pub const MOST_MENTION_NAME_CHARS: usize = 64;

/// What a mention names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Whom {
    /// A person, by the vendor's id for them.
    User,
    /// A group the vendor keeps: a Slack user group, a Discord role.
    Role,
}

/// A person or a group a post pings, by the vendor's own id for them.
///
/// The id is held to its vendor's shape when the post is cut for a target:
/// a Slack user is `U…` or `W…` and a user group `S…`; a Discord user or
/// role is a snowflake; a Matrix user is `@local:server`; a Teams user is
/// a Microsoft Entra object id, a GUID. Matrix and Teams mention people
/// alone, and every other no one.
///
/// ```
/// use lunarlight_chat::{Mention, Post};
///
/// let post = Post::new("Release 2.0", "It is out.")?
///     .mention(Mention::user("U0123ABCD"))
///     .mention(Mention::role("S0456EFGH"));
/// assert_eq!(post.mentions().len(), 2);
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Mention {
    whom: Whom,
    id: String,
    name: Option<String>,
}

impl Mention {
    /// The person whose id is `id`.
    #[must_use]
    pub fn user(id: &str) -> Self {
        Self {
            whom: Whom::User,
            id: id.to_owned(),
            name: None,
        }
    }

    /// The group whose id is `id`: a Slack user group, a Discord role.
    #[must_use]
    pub fn role(id: &str) -> Self {
        Self {
            whom: Whom::Role,
            id: id.to_owned(),
            name: None,
        }
    }

    /// The same mention, shown as `name` where the vendor shows a name the
    /// sender chooses: Teams, which shows the id where none is given. The
    /// name is folded onto one line.
    #[must_use]
    pub fn named(self, name: &str) -> Self {
        Self {
            name: Some(name.split_whitespace().collect::<Vec<_>>().join(" ")),
            ..self
        }
    }

    /// What it names.
    #[must_use]
    pub const fn whom(&self) -> Whom {
        self.whom
    }

    /// The vendor's id for whom it names.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The name it is shown as, where one is given.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The name a Teams mention shows: the one given, else the id.
    pub(crate) fn shown(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    /// Whether it is one `vendor` writes: its id of the vendor's shape for
    /// whom it names, and on Teams a name it can show.
    fn written_on(&self, vendor: Vendor) -> bool {
        match (vendor, self.whom) {
            (Vendor::Slack, Whom::User) => slack_id(&self.id, &['U', 'W']),
            (Vendor::Slack, Whom::Role) => slack_id(&self.id, &['S']),
            (Vendor::Discord, _) => crate::target::snowflake(&self.id),
            (Vendor::Matrix, Whom::User) => matrix_user(&self.id),
            (Vendor::Teams, Whom::User) => is_uuid(&self.id) && shown_name(self.shown()),
            (Vendor::Matrix | Vendor::Teams, Whom::Role)
            | (
                Vendor::Mastodon
                | Vendor::Ntfy
                | Vendor::Gotify
                | Vendor::Apprise
                | Vendor::Webhook,
                _,
            ) => false,
        }
    }

    /// The mention as `vendor`'s text writes it, where its text holds it.
    pub(crate) fn written(&self, vendor: Vendor) -> String {
        match (vendor, self.whom) {
            (Vendor::Slack | Vendor::Discord, Whom::User) => {
                format!("<@{}>", self.id)
            }
            (Vendor::Slack, Whom::Role) => format!("<!subteam^{}>", self.id),
            (Vendor::Discord, Whom::Role) => format!("<@&{}>", self.id),
            (Vendor::Teams, _) => format!("<at>{}</at>", self.shown()),
            (
                Vendor::Matrix
                | Vendor::Mastodon
                | Vendor::Ntfy
                | Vendor::Gotify
                | Vendor::Apprise
                | Vendor::Webhook,
                _,
            ) => self.id.clone(),
        }
    }

    /// The mention as a Matrix pill, a link to the user that a client shows
    /// as a mention.
    pub(crate) fn pill(&self) -> String {
        format!("<a href=\"{MATRIX_TO}#/{id}\">{id}</a>", id = self.id)
    }
}

/// `mentions` held to `vendor`, each named once, in the order first named,
/// at most `most` of them.
///
/// # Errors
///
/// [`Kind::TooManyMentions`] where more than `most` are named;
/// [`Kind::BadMention`] where one is not written as `vendor` writes a
/// mention, or names what `vendor` mentions none of.
pub(crate) fn held(
    mentions: &[Mention],
    vendor: Vendor,
    most: usize,
) -> Result<Vec<Mention>, Error> {
    let mut known: HashSet<(Whom, &str)> = HashSet::new();
    let mut named: Vec<Mention> = Vec::new();
    for mention in mentions {
        if !mention.written_on(vendor) {
            return Err(Error::of(Kind::BadMention, vendor));
        }
        if known.insert((mention.whom, mention.id.as_str())) {
            named.push(mention.clone());
        }
    }
    if named.len() > most {
        return Err(Error::of(Kind::TooManyMentions, vendor).sized(named.len(), most));
    }
    Ok(named)
}

/// Whether `id` is a Slack id that starts with one of `first`, then at
/// least two upper-case ASCII letters or digits.
pub(crate) fn slack_id(id: &str, first: &[char]) -> bool {
    id.strip_prefix(first).is_some_and(|rest| {
        rest.len() >= 2
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    })
}

/// The punctuation a Matrix user id's localpart may hold, the historical
/// ones included, that neither HTML nor a link's fragment reads.
const LOCALPART: &[u8] = b"!$()*+,-./;=?@_~";

/// Whether `user` is written as a Matrix user id, `@local:server`, in
/// characters that a pill's link and its text hold as they are
/// (<https://spec.matrix.org/latest/appendices/#user-identifiers>).
fn matrix_user(user: &str) -> bool {
    user.len() <= 255
        && user
            .strip_prefix('@')
            .and_then(|rest| rest.split_once(':'))
            .is_some_and(|(local, server)| {
                !local.is_empty()
                    && local
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || LOCALPART.contains(&byte))
                    && !server.is_empty()
                    && server
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".-:[]".contains(&byte))
            })
}

/// Whether `name` is one a Teams mention shows as it is, in its text and
/// its entity alike: letters and digits, with spaces, `.` and `-` between
/// them, starting with a letter or a digit, so that no markup in it is read
/// in one and not the other.
fn shown_name(name: &str) -> bool {
    name.chars().count() <= MOST_MENTION_NAME_CHARS
        && name.chars().next().is_some_and(char::is_alphanumeric)
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, ' ' | '.' | '-'))
}

#[cfg(test)]
mod tests;
