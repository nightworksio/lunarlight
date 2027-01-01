//! An answer the caller wrote as its service shows one, and the place of an
//! answer the caller kept.
//!
//! [`Target::answer`] takes Markdown and writes it inert. An application
//! that writes a room's HTML, Slack's `mrkdwn`, Discord's markup or the
//! Markdown of a Teams card itself, with a writer of its own that it holds
//! to its own rules, has its messages already, each a line [`Written`]. So
//! they are sent as they are written, where an answer in Markdown is, a
//! room's under the same transaction ids, and the caller answers for what
//! they say.
//!
//! A command read is answered through its [`Reply`]. An application that
//! answers later than it read, from another process or after a restart,
//! keeps the room, the event and the thread, and makes the reply of them
//! again.

use std::collections::BTreeSet;

use lunarlight_http::{IdempotencyKey, Request};
use lunarlight_lines::Measure;
use lunarlight_markdown::chat::Message;

use super::reply::{Carried, matrix, matrix_buttons, teams};
use super::{Reply, Seen, To};
use crate::act::segment;
use crate::answer::shaped;
use crate::bot::MOST_TEAMS_BOT_BYTES;
use crate::button::Button;
use crate::error::{Error, Kind};
use crate::request::room_url;
use crate::target::{Target, room_id};
use crate::vendor::{
    MOST_DISCORD_CONTENT_CHARS, MOST_MATRIX_CONTENT_BYTES, MOST_SLACK_SECTION_CHARS, Vendor,
};
use crate::written::Written;

impl Reply {
    /// Where the answer to the Matrix command `event`, given in `room`,
    /// goes, in the thread `thread` names by the message it started
    /// under where the command was given in one: as a command read named
    /// them and the caller kept them.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPlace`] where `room` is not a room's id;
    /// [`Kind::BadId`] where `event` or `thread` is not written as an
    /// event's id is.
    pub fn kept(room: &str, event: &str, thread: Option<&str>) -> Result<Self, Error> {
        let vendor = Vendor::Matrix;
        if !room_id(room) {
            return Err(Error::of(Kind::BadPlace, vendor));
        }
        if !shaped(vendor, event) || thread.is_some_and(|root| !shaped(vendor, root)) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        Ok(Self {
            to: To::Matrix {
                room: room.to_owned(),
                event: event.to_owned(),
                thread: thread.map(ToOwned::to_owned),
            },
        })
    }

    /// The Matrix message it answers, the command or the press, where it is
    /// a Matrix reply: with the room, which the command names as its
    /// [`place`](super::Command::place), and the [`thread`](Self::thread),
    /// what a caller keeps to make the reply again.
    #[must_use]
    pub fn event(&self) -> Option<&str> {
        match &self.to {
            To::Matrix { event, .. } => Some(event),
            _ => None,
        }
    }

    /// The Matrix thread its answer goes in, by the message it started
    /// under, where it goes in one.
    #[must_use]
    pub fn thread(&self) -> Option<&str> {
        match &self.to {
            To::Matrix { thread, .. } => thread.as_deref(),
            _ => None,
        }
    }
}

impl Target {
    /// The requests that answer `reply` with `parts`, each a message
    /// already written as its service shows one, seen as `seen` says, in
    /// order.
    ///
    /// Each part is one message, sent as it is written: it is not read as
    /// Markdown, nothing in it is escaped, and it is never cut. It is sent
    /// where an [`answer`](Self::answer) in Markdown is. An answer of no
    /// part is no request.
    ///
    /// - A Matrix room is sent a notice in reply to the command, in its
    ///   thread or one opened under it, and under the transaction id of
    ///   the answer's message of the same index, so that an answer sent
    ///   again is the same message. It names no one to ping.
    /// - Slack is sent the text as `mrkdwn` through the response URL, with
    ///   no token, replacing no message. A mention written in Slack's own
    ///   form pings, as [`note_written`](Self::note_written) says. Each is a
    ///   section of one message where the target is
    ///   [`gathering_sections`](Self::gathering_sections).
    /// - Discord is sent the text as a message's content through the
    ///   interaction's webhook, with no token, the first in place of the word
    ///   that the app is working. It pings no one, whatever the text names.
    /// - Teams is sent the text as the block of a card, in reply to the
    ///   activity, with the bot's token, which goes to the target's own
    ///   service origin alone.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `reply` is another vendor's than the
    /// target, where the target of a Matrix or a Teams reply is not its API's
    /// or its bot's, and for a part with HTML but a Matrix room's;
    /// [`Kind::BadUrl`] where a Teams reply names a service off the target's
    /// origin; [`Kind::TooManyParts`], with the [`sizes`](Error::sizes), for more
    /// than an [`answer`](Self::answer) may be; [`Kind::TooNarrow`], with the sizes,
    /// where a part is longer than a message may be: a Matrix part's content
    /// than the target's [`Limits::message`](crate::Limits::message), or else
    /// [`MOST_MATRIX_CONTENT_BYTES`]; a Teams part's card, in bytes of
    /// UTF-16, than the same, or else [`MOST_TEAMS_BOT_BYTES`]; a Slack part
    /// than [`MOST_SLACK_SECTION_CHARS`] characters, and a Discord part than
    /// [`MOST_DISCORD_CONTENT_CHARS`].
    pub fn answer_written(
        &self,
        reply: &Reply,
        parts: &[Written<'_>],
        seen: Seen,
    ) -> Result<Vec<Request>, Error> {
        self.answer_written_with(reply, parts, seen, &[])
    }

    /// The requests that answer `reply` as
    /// [`answer_written`](Self::answer_written) does, carrying `buttons`
    /// as an [`answer_with`](Self::answer_with) carries them: under the last
    /// message, and on a Matrix room each message the id of the
    /// one action among them, which a reply to one of them presses.
    ///
    /// A part is sent as it is written, so a link is a Matrix part's own to
    /// write, and a button that is one is refused there.
    ///
    /// # Errors
    ///
    /// As [`answer_written`](Self::answer_written)'s, a Matrix part measured
    /// with the action it carries and a Teams part with its buttons. For
    /// Matrix, [`Kind::TooManyButtons`] for a second action,
    /// and [`Kind::Unsupported`] for an action that carries a value or asks
    /// to be confirmed, and for a link; for every other service, as a post's
    /// buttons are refused.
    pub fn answer_written_with(
        &self,
        reply: &Reply,
        parts: &[Written<'_>],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let vendor = self.vendor;
        if reply.vendor() == vendor && vendor != Vendor::Matrix {
            return self.lines_answer(&reply.to, parts, seen, buttons);
        }
        let (room, event, bodies) = self.matrix_bodies(&reply.to, parts, seen, buttons)?;
        Ok(bodies
            .into_iter()
            .enumerate()
            .map(|(index, body)| self.matrix_answer(&room, event, index, body))
            .collect())
    }

    /// The requests that answer `reply` in a Matrix room as
    /// [`answer_written_with`](Self::answer_written_with) does, each part
    /// under the transaction id beside it, which the caller keeps for that
    /// one message, percent-encoded, as a [`note_written`](Self::note_written)
    /// is sent under one: a caller that names each thing it does by a key
    /// of its own names its answers so too.
    ///
    /// Nothing is added to a key and nothing made of it, so an answer sent
    /// again under its key is the same message, whichever version of this
    /// crate sends it. Parts past the limit are refused and none is cut.
    ///
    /// A homeserver takes two messages under one transaction id as one sent
    /// twice, and the second would be lost, so each part has a key of its
    /// own.
    ///
    /// # Errors
    ///
    /// As [`answer_written_with`](Self::answer_written_with)'s;
    /// [`Kind::Unsupported`] for every other service, which takes no key
    /// for an answer; [`Kind::NoKey`] where two parts name one key;
    /// [`Kind::BadId`] where a key is `.` or `..`, which a URL's path reads
    /// as a step.
    pub fn answer_written_keyed(
        &self,
        reply: &Reply,
        parts: &[(Written<'_>, &IdempotencyKey)],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let (lines, keys): (Vec<Written<'_>>, Vec<&str>) = parts
            .iter()
            .map(|(line, key)| (*line, key.as_str()))
            .unzip();
        let (room, _, bodies) = self.matrix_bodies(&reply.to, &lines, seen, buttons)?;
        let mut named = BTreeSet::new();
        if !keys.iter().all(|key| named.insert(*key)) {
            return Err(Error::of(Kind::NoKey, self.vendor));
        }
        bodies
            .into_iter()
            .zip(keys)
            .map(|(body, key)| Ok(self.matrix_sent(&room, &segment(self.vendor, key)?, body)))
            .collect()
    }

    /// The URL of the Matrix room `to` names, the event it answers, and the
    /// content of each of `parts` as its message, in order.
    ///
    /// # Errors
    ///
    /// As [`answer_written_with`](Self::answer_written_with)'s for a Matrix
    /// room, and [`Kind::Unsupported`] where either is no Matrix room's.
    fn matrix_bodies<'t>(
        &self,
        to: &'t To,
        parts: &[Written<'_>],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<(String, &'t str, Vec<String>), Error> {
        let vendor = self.vendor;
        let (
            Some(base),
            Vendor::Matrix,
            To::Matrix {
                room,
                event,
                thread,
            },
        ) = (self.api_base(), vendor, to)
        else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        let (action, links) = matrix_buttons(buttons)?;
        if !links.is_empty() {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        self.few(parts.len())?;
        let member = format!("{}.button", self.marking);
        let pressed = action.map(|id| (member.as_str(), id));
        let most = self
            .limits
            .most_message()
            .unwrap_or(MOST_MATRIX_CONTENT_BYTES);
        let room = room_url(base, room)?;
        let bodies = parts
            .iter()
            .map(|part| {
                let line = (part.text(), part.html());
                let body = matrix(line, event, thread.as_deref(), seen, pressed);
                if body.len() > most {
                    return Err(Error::of(Kind::TooNarrow, vendor).sized(body.len(), most));
                }
                Ok(body)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((room, event, bodies))
    }

    /// The requests that answer where `to` names, on a service whose markup
    /// is a text alone, with `parts`, as they are written, `buttons` under
    /// the last.
    fn lines_answer(
        &self,
        to: &To,
        parts: &[Written<'_>],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let vendor = self.vendor;
        if parts.iter().any(|part| part.html().is_some()) {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let buttons = self.held_buttons(buttons)?;
        let gathered = match to {
            To::Slack { url } if self.gathers_sections() => Some(url),
            _ => None,
        };
        if gathered.is_none() {
            self.few(parts.len())?;
        }
        let last = parts.len().saturating_sub(1);
        let shown = |index: usize| if index == last { &buttons[..] } else { &[] };
        for (index, part) in parts.iter().enumerate() {
            let (size, most) = self.line_size(to, part.text(), shown(index));
            if size > most {
                return Err(Error::of(Kind::TooNarrow, vendor).sized(size, most));
            }
        }
        if let Some(url) = gathered {
            let sections: Vec<&str> = parts.iter().map(Written::text).collect();
            return self.gathered(url, &sections, seen, &buttons);
        }
        parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let line = Message::from_parts(part.text().to_owned(), None);
                let carried = Carried {
                    buttons: shown(index),
                    pressed: None,
                };
                self.answered(to, index, &line, seen, &carried)
            })
            .collect()
    }

    /// How long a part `text` of an answer to `to` is with `buttons` under
    /// it, and how long it may be, as its service counts it: in characters,
    /// but for Teams, whose whole message is counted in bytes of UTF-16.
    fn line_size(&self, to: &To, text: &str, buttons: &[Button]) -> (usize, usize) {
        let chars = text.chars().count();
        match to {
            To::Teams { activity, .. } => {
                let units = Measure::Utf16.count(&teams(text, activity, buttons));
                let most = self.limits.most_message().unwrap_or(MOST_TEAMS_BOT_BYTES);
                (units.saturating_mul(2), most)
            }
            To::Discord { .. } => (chars, MOST_DISCORD_CONTENT_CHARS),
            _ => (chars, MOST_SLACK_SECTION_CHARS),
        }
    }
}

#[cfg(test)]
mod tests;
