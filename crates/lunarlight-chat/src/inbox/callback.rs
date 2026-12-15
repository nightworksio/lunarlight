//! A Discord member typing into an option that completes, and the answers
//! Discord takes through an interaction's callback
//! (<https://discord.com/developers/docs/interactions/receiving-and-responding#create-interaction-response>).
//!
//! An interaction Discord posts to an endpoint is answered in the
//! response to that post, as [`Inbox::acknowledgement`] and
//! [`Inbox::completed`] write it. One the bot's own Gateway session
//! carries has no response to answer in, so the same answer goes to the
//! interaction's callback, as [`Target::callback`] writes it.

use lunarlight_http::{Method, Request};
use lunarlight_json::New;
use lunarlight_secret::{Secret, SecretText};

use super::discord::TOKEN;
use super::{DISCORD_DEFERRED, DISCORD_EPHEMERAL, Inbox, Reply, Seen, Taking, To};
use crate::act::segment;
use crate::error::{Error, Kind};
use crate::target::{DISCORD_API, Target, Way};
use crate::vendor::Vendor;

/// The most choices an answer to a member typing offers: the most Discord
/// shows
/// (<https://discord.com/developers/docs/interactions/receiving-and-responding#interaction-response-object-autocomplete>).
pub const MOST_CHOICES: usize = 25;
/// The most characters of a choice's name, and of its value
/// (<https://discord.com/developers/docs/interactions/application-commands#application-command-object-application-command-option-choice-structure>).
pub const MOST_CHOICE_CHARS: usize = 100;

/// Discord's answer that offers the choices of what a member typed.
const DISCORD_CHOICES: &str = "8";

/// A member typing into an option of a Discord command that completes:
/// what has been typed so far, to be answered at once with the choices it
/// completes to.
#[derive(Debug, Clone)]
pub struct Completing {
    pub(crate) name: String,
    pub(crate) focused: String,
    pub(crate) typed: String,
    pub(crate) place: String,
    pub(crate) user: String,
    pub(crate) reply: Reply,
}

impl Completing {
    /// The command typed into, with its subcommands after it, each after a
    /// space, as [`Command::name`](super::Command::name) names one.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The option being typed into, by its name.
    #[must_use]
    pub fn focused(&self) -> &str {
        &self.focused
    }

    /// What has been typed into it so far, as Discord sends it: text, or a
    /// number written as JSON writes it.
    #[must_use]
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// The channel it is typed in.
    #[must_use]
    pub fn place(&self) -> &str {
        &self.place
    }

    /// The member typing, by Discord's id for them.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// Where the choices go, where no response to Discord's post carries
    /// them.
    #[must_use]
    pub const fn reply(&self) -> &Reply {
        &self.reply
    }
}

/// An answer through a Discord interaction's callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Callback<'a> {
    /// The word that the app is working, seen as `Seen` says, which
    /// [`Target::answer`] then takes the place of.
    Defer(Seen),
    /// The choices a member's typing completes to, each its name, shown,
    /// and its value, given to the command once chosen.
    Choices(&'a [(&'a str, &'a str)]),
}

impl Target {
    /// The request that answers the Discord interaction `reply` names with
    /// `callback`, through the interaction's own callback, where the bot's
    /// Gateway session carried it and no response to a post can. The
    /// interaction's token in its URL is all it needs: it goes with no
    /// other, to the target's own API where it reaches one and to
    /// Discord's otherwise.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target or `reply` is not Discord's;
    /// [`Kind::TooManyChoices`] and [`Kind::BadName`] as
    /// [`Inbox::completed`] names them.
    pub fn callback(&self, reply: &Reply, callback: Callback<'_>) -> Result<Request, Error> {
        let vendor = self.vendor;
        let To::Discord {
            token, interaction, ..
        } = &reply.to
        else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        if vendor != Vendor::Discord {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let body = match callback {
            Callback::Defer(seen) => deferred(seen),
            Callback::Choices(choices) => offered(choices)?,
        };
        let base = match &self.way {
            Way::Api { base, .. } => base.as_str(),
            _ => DISCORD_API,
        };
        let url = SecretText::plain(format!("{base}/interactions/{}/", segment(interaction)))
            .and_secret(Secret::named(TOKEN, segment(token.expose())))
            .and("/callback");
        Ok(self.tokenless(Request::new(Method::Post, url), body))
    }
}

impl Inbox {
    /// The body a Discord member's typing, a [`Completing`], is answered
    /// with at once, with `200 OK`: `choices`, each its name and its value,
    /// in the order given.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Discord;
    /// [`Kind::TooManyChoices`] where there are more than
    /// [`MOST_CHOICES`]; [`Kind::BadName`] where a choice's name or value
    /// is empty or longer than [`MOST_CHOICE_CHARS`].
    pub fn completed(&self, choices: &[(&str, &str)]) -> Result<String, Error> {
        match self.taking {
            Taking::Discord { .. } => offered(choices),
            _ => Err(Error::of(Kind::Unsupported, self.vendor())),
        }
    }
}

/// Discord's word that the app is working, seen as `seen` says.
pub(super) fn deferred(seen: Seen) -> String {
    let mut members = vec![("type", New::Number(DISCORD_DEFERRED))];
    if seen == Seen::Asker {
        members.push((
            "data",
            New::Object(vec![("flags", New::Number(DISCORD_EPHEMERAL))]),
        ));
    }
    New::Object(members).compact()
}

/// Discord's answer that offers `choices`, each held to what Discord
/// shows.
fn offered(choices: &[(&str, &str)]) -> Result<String, Error> {
    if choices.len() > MOST_CHOICES {
        return Err(
            Error::of(Kind::TooManyChoices, Vendor::Discord).sized(choices.len(), MOST_CHOICES)
        );
    }
    let shown = |text: &str| !text.is_empty() && text.chars().count() <= MOST_CHOICE_CHARS;
    if !choices
        .iter()
        .all(|(name, value)| shown(name) && shown(value))
    {
        return Err(Error::of(Kind::BadName, Vendor::Discord));
    }
    let offered = choices
        .iter()
        .map(|(name, value)| {
            New::Object(vec![
                ("name", New::String(name)),
                ("value", New::String(value)),
            ])
        })
        .collect();
    Ok(New::Object(vec![
        ("type", New::Number(DISCORD_CHOICES)),
        ("data", New::Object(vec![("choices", New::Array(offered))])),
    ])
    .compact())
}

#[cfg(test)]
mod tests;
