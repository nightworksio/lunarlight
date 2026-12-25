//! A post's marker on the link a Discord webhook posts.
//!
//! A marker is written where the target reads it back, and a webhook
//! reads no history. A bot of the same server does: it reads the
//! channel's history as the webhook's own account, whose id is the
//! webhook's, and finds each post by the marker on its link, as it finds
//! its own. So a webhook writes the marker where the caller says its
//! posts are read back so, and nowhere else.

use crate::error::{Error, Kind};
use crate::target::{Target, Way};
use crate::vendor::Vendor;

/// Where a post's marker is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marked {
    /// Where the target itself reads it back, and nowhere else.
    WhereRead,
    /// On the link a Discord webhook posts as well.
    OnLinks,
}

impl Target {
    /// The same Discord webhook, a post's [`marker`](crate::Post::marker)
    /// and its [`route`](crate::Post::route) written on its link as a
    /// bot's are: as the link's fragment, where it has none, or in place
    /// of its own where the target is
    /// [`replacing_fragments`](Self::replacing_fragments).
    ///
    /// A webhook reads no history, so its posts are otherwise unmarked. A
    /// bot that reads the channel finds them where it asks for the
    /// [`history`](Self::history) of the webhook's own account, the
    /// [`Account`](crate::Account) kept under the webhook's id, the number
    /// in its URL, which each message a webhook posts names as its author
    /// (<https://discord.com/developers/docs/resources/message#message-object>).
    /// [`Thread::marked`](crate::Thread::marked) says whether a post was
    /// marked.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord webhook:
    /// every other writes a marker where it reads one back, and nowhere
    /// it does not.
    pub fn marking_links(self) -> Result<Self, Error> {
        if !matches!(
            (&self.way, self.vendor),
            (Way::Webhook { .. }, Vendor::Discord)
        ) {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        Ok(Self {
            marked: Marked::OnLinks,
            ..self
        })
    }

    /// Whether it is a Discord webhook that writes a post's marker on its
    /// link.
    #[must_use]
    pub const fn marks_links(&self) -> bool {
        matches!(self.marked, Marked::OnLinks)
    }
}

#[cfg(test)]
mod tests;
