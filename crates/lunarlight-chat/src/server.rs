//! What a Mastodon server allows of a status, and whether the account
//! approves who follows it.
//!
//! A server sets its own longest status and what it counts a web address
//! as, and an application that cuts a post to Mastodon's own numbers posts
//! less than one server takes and more than another. So the server is asked
//! once, and the target told: [`Limits::message`](crate::Limits::message)
//! takes the longest status, and
//! [`Statuses::counting_urls_as`](crate::Statuses::counting_urls_as) what
//! an address counts as.
//!
//! A status for followers alone is private only where the account approves
//! each of them, so an account says whether it is locked.

use lunarlight_http::{Request, Response};
use lunarlight_json::Node;

use crate::answer::MOST_ANSWER_BYTES;
use crate::error::{Error, Kind};
use crate::history::{Account, at, number};
use crate::target::{Target, Way};
use crate::vendor::Vendor;

/// What a Mastodon server allows of a status, as it says itself
/// (<https://docs.joinmastodon.org/entities/Instance/#configuration>).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusLimits {
    characters: usize,
    url_length: usize,
}

impl StatusLimits {
    /// The most characters of a status, its content warning with it: its
    /// `max_characters`, one at least.
    #[must_use]
    pub const fn characters(&self) -> usize {
        self.characters
    }

    /// The characters each web address counts as, however long it is: its
    /// `characters_reserved_per_url`.
    #[must_use]
    pub const fn url_length(&self) -> usize {
        self.url_length
    }

    /// What the answer `root` says, where it says both.
    fn read(root: &Node<'_>) -> Option<Self> {
        let statuses = at(&at(root, "configuration")?, "statuses")?;
        let of = |name: &str| usize::try_from(number(&statuses, name)?).ok();
        Some(Self {
            characters: of("max_characters").filter(|most| *most > 0)?,
            url_length: of("characters_reserved_per_url")?,
        })
    }
}

impl Account {
    /// Whether a Mastodon account approves each follower by hand, as its
    /// `verify_credentials` says in `locked`
    /// (<https://docs.joinmastodon.org/entities/Account/#locked>): where
    /// it does not, anyone follows it and reads what it posts for its
    /// followers alone. Nothing for an account kept, of another vendor, or
    /// where the server does not say.
    #[must_use]
    pub const fn locked(&self) -> Option<bool> {
        self.locked
    }
}

impl Target {
    /// The request that asks what the target's Mastodon server allows:
    /// `/api/v2/instance`, which Mastodon answers from version 4.0 on
    /// (<https://docs.joinmastodon.org/methods/instance/#v2>). It reads at
    /// most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Mastodon account.
    pub fn status_limits(&self) -> Result<Request, Error> {
        let base = self.mastodon_server()?;
        Ok(self.reading(format!("{base}/api/v2/instance"), MOST_ANSWER_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`status_limits`](Self::status_limits) wrote, says the server allows. The
    /// numbers are the server's own word: a post is cut to them only where
    /// the caller sets them.
    ///
    /// # Errors
    ///
    /// Those of [`status_limits`](Self::status_limits); a refusal where the answer is
    /// one, as [`read`](Self::read) says it, such as the `404` of a server
    /// that has no such answer; and [`Kind::Refused`] where the answer does
    /// not say both as whole numbers, the most characters above none.
    pub fn read_status_limits(&self, response: &Response) -> Result<StatusLimits, Error> {
        self.mastodon_server()?;
        self.listing(response, StatusLimits::read)
    }

    /// The base of a Mastodon account's server.
    pub(crate) fn mastodon_server(&self) -> Result<&str, Error> {
        match (&self.way, self.vendor) {
            (Way::Server { base, .. }, Vendor::Mastodon) => Ok(base),
            _ => Err(Error::of(Kind::Unsupported, self.vendor)),
        }
    }
}

#[cfg(test)]
mod tests;
