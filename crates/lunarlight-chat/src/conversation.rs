//! What a Slack token may do and what its channel is, read before a post
//! goes to it: the scopes the token was granted, whether its app is
//! installed across an Enterprise Grid organization, and whether the
//! channel is private or open, archived, and shared beyond its workspace.
//!
//! An application that checks its setup asks once what its token lacks,
//! rather than learning it from the first refusal. One that tells one
//! team something meant for it alone asks who else may read the channel
//! first: a channel that is open, or shared with another organization
//! through Slack Connect, is read by more than the team, and an archived
//! one takes no post at all.

use lunarlight_http::{Request, Response};

use crate::act::segment;
use crate::answer::{MOST_ANSWER_BYTES, member, object};
use crate::error::{Error, Kind};
use crate::history::{Account, flag};
use crate::target::{Target, Way};
use crate::vendor::Vendor;

/// The most bytes of the scopes a Slack token names that are read: many
/// times every scope Slack has, written together, and a longer list is
/// not read as the token's.
pub const MOST_SCOPES_BYTES: usize = 8 * 1024;
/// The header every answer of Slack's Web API names its token's scopes
/// in (<https://docs.slack.dev/authentication/installing-with-oauth/>).
const SLACK_SCOPES: &str = "X-OAuth-Scopes";

impl Account {
    /// The scopes its token was granted, where the vendor said, in the
    /// order it named them: those a Slack `auth.test` answer names in its
    /// `X-OAuth-Scopes` header, so that what a token lacks is known before
    /// a request is refused for it. Nothing for an account kept, or where
    /// the header is not there, longer than [`MOST_SCOPES_BYTES`], or
    /// names a scope not written as Slack writes one: lower-case ASCII
    /// letters, digits, `:`, `.`, `_` and `-`.
    #[must_use]
    pub fn scopes(&self) -> Option<&[String]> {
        self.scopes.as_deref()
    }

    /// Whether its Slack app is installed across an Enterprise Grid
    /// organization, as `auth.test`'s `is_enterprise_install` says, as an
    /// installation's answer does
    /// (<https://docs.slack.dev/authentication/installing-with-oauth/>):
    /// such an app names the workspace of each call, as a target
    /// [`in_team`](Target::in_team) does. Nothing for an account kept, of
    /// another vendor, or where Slack does not say.
    #[must_use]
    pub const fn enterprise_install(&self) -> Option<bool> {
        self.enterprise_install
    }
}

/// The scopes the Slack answer `response` names in its `X-OAuth-Scopes`
/// header, parted by commas, where each is written as a scope is.
pub(crate) fn granted(response: &Response) -> Option<Vec<String>> {
    let named = response.headers.get(SLACK_SCOPES)?.expose();
    if named.len() > MOST_SCOPES_BYTES {
        return None;
    }
    named
        .split(',')
        .map(str::trim)
        .filter(|scope| !scope.is_empty())
        .map(|scope| {
            let written = scope.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b':' | b'.' | b'_' | b'-')
            });
            written.then(|| scope.to_owned())
        })
        .collect()
}

/// What a Slack channel is, as `conversations.info` says
/// (<https://docs.slack.dev/reference/methods/conversations.info/>).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conversation {
    /// What Slack says of it, one bit for each of its flags.
    said: u8,
}

/// The bit of a private channel.
const PRIVATE: u8 = 1;
/// The bit of an archived channel.
const ARCHIVED: u8 = 1 << 1;
/// The bit of a channel shared beyond its workspace.
const SHARED: u8 = 1 << 2;
/// The bit of a channel shared with another organization.
const EXTERNALLY_SHARED: u8 = 1 << 3;
/// The bit of a channel another organization is invited to share.
const PENDING_EXTERNALLY_SHARED: u8 = 1 << 4;
/// The bit of a channel shared across its organization.
const ORG_SHARED: u8 = 1 << 5;

impl Conversation {
    /// Whether Slack says the flag `bit`.
    const fn says(self, bit: u8) -> bool {
        self.said & bit != 0
    }

    /// Whether it is private: read by its members alone, where an open
    /// channel is joined by anyone of its workspace.
    #[must_use]
    pub const fn private(&self) -> bool {
        self.says(PRIVATE)
    }

    /// Whether it is archived, and so takes no post.
    #[must_use]
    pub const fn archived(&self) -> bool {
        self.says(ARCHIVED)
    }

    /// Whether it is shared beyond its workspace, with another workspace
    /// or another organization.
    #[must_use]
    pub const fn shared(&self) -> bool {
        self.says(SHARED)
    }

    /// Whether it is shared with another organization through Slack
    /// Connect.
    #[must_use]
    pub const fn externally_shared(&self) -> bool {
        self.says(EXTERNALLY_SHARED)
    }

    /// Whether another organization is invited to share it through Slack
    /// Connect and has not yet joined: who reads it may grow with nothing
    /// done here.
    #[must_use]
    pub const fn pending_externally_shared(&self) -> bool {
        self.says(PENDING_EXTERNALLY_SHARED)
    }

    /// Whether it is shared with every workspace of its Enterprise Grid
    /// organization.
    #[must_use]
    pub const fn org_shared(&self) -> bool {
        self.says(ORG_SHARED)
    }
}

impl Target {
    /// The request that asks what the target's channel is: Slack's
    /// `conversations.info`, of its workspace where the target is
    /// [`in_team`](Self::in_team), which a bot's token asks with the
    /// `channels:read` scope for an open channel and `groups:read` for a
    /// private one. It reads at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API.
    pub fn conversation(&self) -> Result<Request, Error> {
        let (Way::Api { base, place, .. }, Vendor::Slack) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = format!(
            "{base}/conversations.info?channel={}{}",
            segment(place),
            self.team_query('&'),
        );
        Ok(self.reading(url, MOST_ANSWER_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`conversation`](Self::conversation) wrote, says the channel is.
    ///
    /// Slack names whether a channel is private, archived, shared and
    /// shared with another organization of every channel, and whether it
    /// is shared across its organization or invited to be shared with
    /// another only where it is, so either is false where it is not named.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), such as [`Kind::AuthFailed`] with Slack's
    /// `missing_scope` and the scope it [`needed`](Error::needed); and
    /// [`Kind::Refused`] with the status where the answer does not name
    /// each of the four Slack names of every channel.
    pub fn read_conversation(&self, response: &Response) -> Result<Conversation, Error> {
        let vendor = self.vendor;
        self.read(response)?;
        let unread =
            || Error::of(Kind::Refused, vendor).answered(response.status, None, None, None);
        let read = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES)
            .and_then(object)
            .ok_or_else(unread)?;
        let channel = member(&read, "channel").ok_or_else(unread)?;
        let mut said = 0;
        for (name, bit) in [
            ("is_private", PRIVATE),
            ("is_archived", ARCHIVED),
            ("is_shared", SHARED),
            ("is_ext_shared", EXTERNALLY_SHARED),
        ] {
            if flag(&channel, name).ok_or_else(unread)? {
                said |= bit;
            }
        }
        for (name, bit) in [
            ("is_pending_ext_shared", PENDING_EXTERNALLY_SHARED),
            ("is_org_shared", ORG_SHARED),
        ] {
            if flag(&channel, name) == Some(true) {
                said |= bit;
            }
        }
        Ok(Conversation { said })
    }
}

#[cfg(test)]
mod tests;
