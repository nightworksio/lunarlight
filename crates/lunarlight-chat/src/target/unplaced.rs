//! A bot's API reached in no place of it: no channel, no room and no
//! conversation.
//!
//! Much of what a bot does is not done in a place. Discord's commands and
//! roles are an application's and a server's, an interaction is answered
//! where it was given, and who a token is concerns the token alone. A caller
//! that does only that has no place to name, and one it made up would be
//! where a mistake is posted to.

use lunarlight_secret::Secret;

use super::{DISCORD_API, SLACK_API, Target, Way, base, carried};
use crate::error::Error;
use crate::vendor::Vendor;

impl Target {
    /// Slack's Web API at [`SLACK_API`], as the app whose bot token is
    /// `token`, in no channel: for who it posts as
    /// ([`whoami`](Self::whoami)), its app's id and its page, and the
    /// answers to its commands and presses, which go through a response URL.
    ///
    /// It posts nowhere: [`cut`](Self::cut), and every request in a channel,
    /// are refused as [`Kind::Unsupported`](crate::Kind::Unsupported).
    ///
    /// # Errors
    ///
    /// [`Kind::BadToken`](crate::Kind::BadToken) as [`slack`](Self::slack).
    pub fn slack_unplaced(token: Secret<String>) -> Result<Self, Error> {
        Self::unplaced(Vendor::Slack, SLACK_API.to_owned(), token)
    }

    /// Discord's API at [`DISCORD_API`], as the bot whose token is `token`,
    /// in no channel: for its application's commands
    /// ([`register`](Self::register)), a server's roles and the bot's
    /// [`standing`](Self::standing) there, who it is, and the answers to its
    /// interactions.
    ///
    /// ```
    /// use lunarlight_chat::{Kind, Post, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let bot = Target::discord_unplaced(Secret::new("token".to_owned()))?;
    /// assert!(bot.give_role("1", "2", "3").is_ok());
    /// let refused = bot.cut(&Post::new("Up", "It is up.")?).unwrap_err();
    /// assert_eq!(refused.reason(), Kind::Unsupported);
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`slack_unplaced`](Self::slack_unplaced).
    pub fn discord_unplaced(token: Secret<String>) -> Result<Self, Error> {
        Self::unplaced(Vendor::Discord, DISCORD_API.to_owned(), token)
    }

    /// The Matrix homeserver at `homeserver`, as the account whose access
    /// token is `token`, in no room: for who it is, what is said in every
    /// room it is in ([`sync_joined`](Self::sync_joined)), and the answers
    /// to its commands, each in the room it was given in.
    /// [`in_room`](Self::in_room) gives it a room.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`](crate::Kind::BadUrl) and
    /// [`Kind::BadToken`](crate::Kind::BadToken) as
    /// [`matrix`](Self::matrix).
    pub fn matrix_unplaced(homeserver: &str, token: Secret<String>) -> Result<Self, Error> {
        Self::unplaced(Vendor::Matrix, base(homeserver, Vendor::Matrix)?, token)
    }

    /// A Teams bot on the service at `service`, with the access token
    /// `token`, in no conversation: for the answers to its commands and
    /// presses, each in reply to its activity, on this service's origin
    /// alone.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`](crate::Kind::BadUrl) and
    /// [`Kind::BadToken`](crate::Kind::BadToken) as
    /// [`teams_bot`](Self::teams_bot).
    pub fn teams_bot_unplaced(service: &str, token: Secret<String>) -> Result<Self, Error> {
        Self::unplaced(Vendor::Teams, base(service, Vendor::Teams)?, token)
    }

    /// The API of `vendor` at `base`, reached with `token`, in no place.
    fn unplaced(vendor: Vendor, base: String, token: Secret<String>) -> Result<Self, Error> {
        let token = carried(token, vendor)?;
        Ok(Self::reached(vendor, Way::Unplaced { base, token }))
    }

    /// Whether it posts anywhere: any target but a bot in no place, such as
    /// [`discord_unplaced`](Self::discord_unplaced) makes.
    #[must_use]
    pub const fn is_placed(&self) -> bool {
        !matches!(self.way, Way::Unplaced { .. })
    }
}

#[cfg(test)]
mod tests;
