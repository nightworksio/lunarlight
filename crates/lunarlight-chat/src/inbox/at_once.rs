//! An answer in the response to the delivery itself, where its service
//! shows one there: a text to a Slack slash command, and a card to a press
//! of a Teams card's button.
//!
//! [`Inbox::acknowledgement`] says a delivery has come, and its answer
//! follows by a request of its own. An app that has its answer at once says
//! it in the response and sends nothing after, where the service reads the
//! response as an answer.

use lunarlight_json::New;
use lunarlight_lines::Measure;
use lunarlight_markdown::chat::Message;

use super::reply::slack_said;
use super::{Inbox, Interaction, Seen, Taking};
use crate::bot::MOST_TEAMS_BOT_BYTES;
use crate::button::{self, Button, held_of};
use crate::error::{Error, Kind};
use crate::limits::Limits;
use crate::vendor::{MOST_SLACK_BLOCKS, MOST_SLACK_SECTION_CHARS, Vendor};
use crate::write::{CARD, CARD_VERSION, bare_card, block};

impl Inbox {
    /// The body the delivery that `read` was read from is answered with at
    /// once, with `200 OK` and a `Content-Type` of `application/json`, where
    /// its service shows an answer there: `markdown`, written in the
    /// service's markup, inert as a post's is, and `buttons` under it, as a
    /// post carries them. Nothing is sent after it.
    ///
    /// - A Slack slash command is answered with a message, seen as `seen`
    ///   says
    ///   (<https://docs.slack.dev/interactivity/implementing-slash-commands>,
    ///   "Sending an immediate response"): one section, or as many as the
    ///   text takes, [`MOST_SLACK_BLOCKS`] blocks of them and the buttons at
    ///   most. Slack waits three seconds for it, and reads a body of another
    ///   content type as the text itself. What a Socket Mode session
    ///   received is acknowledged through the session, and not with this.
    /// - A press of a Teams card's button is answered with a card, which
    ///   Teams shows in place of the pressed one
    ///   (<https://learn.microsoft.com/en-us/adaptive-cards/authoring-cards/universal-action-model>,
    ///   "Response format"). Teams shows an answer to a press to who pressed
    ///   it, whatever `seen` says.
    ///
    /// None for every other delivery, whose response shows no answer: it is
    /// answered with its [`acknowledgement`](Self::acknowledgement), and
    /// what is said follows through [`Target::answer`](crate::Target::answer).
    ///
    /// ```
    /// use lunarlight_chat::{Inbox, Seen};
    ///
    /// // Nothing was read, so there is nothing to answer.
    /// assert_eq!(Inbox::slack().at_once(&[], "Done.", Seen::Asker, &[])?, None);
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Markdown`] where the Markdown is not read; as a post's
    /// buttons are refused, [`Kind::Unsupported`], [`Kind::TooManyButtons`]
    /// and [`Kind::BadButton`]; [`Kind::TooManyParts`], with the
    /// [`sizes`](Error::sizes), for a text of more sections than one Slack
    /// message holds; and [`Kind::TooNarrow`], with the sizes, for a Teams
    /// answer longer than [`MOST_TEAMS_BOT_BYTES`] as UTF-16. Neither is
    /// cut: the response is one message.
    pub fn at_once(
        &self,
        read: &[Interaction],
        markdown: &str,
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Option<String>, Error> {
        match (&self.taking, read.first()) {
            (Taking::Slack { .. }, Some(Interaction::Command(_))) => {
                slack(markdown, seen, buttons).map(Some)
            }
            (Taking::Teams { .. }, Some(Interaction::Press(_))) => {
                teams(markdown, buttons).map(Some)
            }
            _ => Ok(None),
        }
    }
}

/// The message a Slack slash command is answered with at once.
fn slack(markdown: &str, seen: Seen, buttons: &[Button]) -> Result<String, Error> {
    let vendor = Vendor::Slack;
    let buttons = held_of(vendor, true, buttons)?;
    let profile = vendor
        .profile()
        .limits(Limits::new().markdown_limits())
        .length(Measure::Chars, MOST_SLACK_SECTION_CHARS);
    let parts = profile
        .chunk_fitting(markdown, |message, part| profile.fits(message, part))
        .map_err(|error| Error::unreadable(&error, vendor))?;
    let most = most_sections(&buttons);
    if parts.len() > most {
        return Err(Error::of(Kind::TooManyParts, vendor).sized(parts.len(), most));
    }
    let sections: Vec<&str> = parts.iter().map(Message::body).collect();
    Ok(New::Object(slack_said(&sections, &buttons, seen)).compact())
}

/// The most sections of one Slack message that carries `buttons`, which
/// are a block of their own.
pub(super) const fn most_sections(buttons: &[Button]) -> usize {
    if buttons.is_empty() {
        MOST_SLACK_BLOCKS
    } else {
        MOST_SLACK_BLOCKS.saturating_sub(1)
    }
}

/// The card a press of a Teams card's button is answered with.
fn teams(markdown: &str, buttons: &[Button]) -> Result<String, Error> {
    let vendor = Vendor::Teams;
    let buttons = held_of(vendor, true, buttons)?;
    let text = vendor
        .profile()
        .limits(Limits::new().markdown_limits())
        .convert(markdown)
        .map_err(|error| Error::unreadable(&error, vendor))?;
    let (actions, version) = button::teams(&buttons, CARD_VERSION);
    let card = bare_card(vec![block(text.body())], actions, Vec::new(), version);
    let body = New::Object(vec![
        ("statusCode", New::from(200_u16)),
        ("type", New::String(CARD)),
        ("value", card),
    ])
    .compact();
    // Counted as the Bot Framework counts a message: in bytes of UTF-16.
    let size = Measure::Utf16.count(&body).saturating_mul(2);
    if size > MOST_TEAMS_BOT_BYTES {
        return Err(Error::of(Kind::TooNarrow, vendor).sized(size, MOST_TEAMS_BOT_BYTES));
    }
    Ok(body)
}

#[cfg(test)]
mod tests;
