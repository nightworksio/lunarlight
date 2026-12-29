//! An answer the caller wrote as a Matrix room or Slack shows one, and
//! the place of an answer the caller kept.
//!
//! [`Target::answer`] takes Markdown and writes it inert. An application
//! that writes a room's HTML or Slack's `mrkdwn` itself, with a writer of
//! its own that it holds to its own rules, has its messages already, each
//! a line [`Written`]. So they are sent as they are written, where an
//! answer in Markdown is, a room's under the same transaction ids, and the
//! caller answers for what they say.
//!
//! A command read is answered through its [`Reply`]. An application that
//! answers later than it read, from another process or after a restart,
//! keeps the room, the event and the thread, and makes the reply of them
//! again.

use lunarlight_http::Request;
use lunarlight_markdown::chat::Message;

use super::reply::{Carried, matrix, matrix_buttons};
use super::{Reply, Seen, To};
use crate::answer::shaped;
use crate::button::Button;
use crate::error::{Error, Kind};
use crate::request::room_url;
use crate::target::{Target, Way, room_id};
use crate::vendor::{MOST_MATRIX_CONTENT_BYTES, MOST_SLACK_SECTION_CHARS, Vendor};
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
    /// already written as a Matrix room or Slack shows one, seen as `seen`
    /// says, in order.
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
    ///   form pings, as [`note_written`](Self::note_written) says.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `reply` is neither a Matrix room's nor
    /// Slack's or is another vendor's than the target, where the target of
    /// a Matrix reply is not a room's API, and for a Slack part with HTML;
    /// [`Kind::TooManyParts`], with the [`sizes`](Error::sizes), for more
    /// than an [`answer`](Self::answer) may be; [`Kind::TooNarrow`], with the sizes,
    /// where a Matrix part's content is longer than the target's
    /// [`Limits::message`](crate::Limits::message), or else
    /// [`MOST_MATRIX_CONTENT_BYTES`], or a Slack part than
    /// [`MOST_SLACK_SECTION_CHARS`] characters.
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
    /// as an [`answer_with`](Self::answer_with) carries them: Slack's under
    /// the last message, and on a Matrix room each message the id of the
    /// one action among them, which a reply to one of them presses.
    ///
    /// A part is sent as it is written, so a link is a Matrix part's own to
    /// write, and a button that is one is refused there.
    ///
    /// # Errors
    ///
    /// As [`answer_written`](Self::answer_written)'s, a Matrix part measured
    /// with the action it carries. For Slack, as a post's buttons are
    /// refused; for Matrix, [`Kind::TooManyButtons`] for a second action,
    /// and [`Kind::Unsupported`] for an action that carries a value or asks
    /// to be confirmed, and for a link.
    pub fn answer_written_with(
        &self,
        reply: &Reply,
        parts: &[Written<'_>],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let vendor = self.vendor;
        let unsupported = || Error::of(Kind::Unsupported, vendor);
        if let (Vendor::Slack, To::Slack { .. }) = (vendor, &reply.to) {
            return self.slack_answer(&reply.to, parts, seen, buttons);
        }
        let (
            Way::Api { base, .. },
            Vendor::Matrix,
            To::Matrix {
                room,
                event,
                thread,
            },
        ) = (&self.way, vendor, &reply.to)
        else {
            return Err(unsupported());
        };
        let (action, links) = matrix_buttons(buttons)?;
        if !links.is_empty() {
            return Err(unsupported());
        }
        self.few(parts.len())?;
        let member = format!("{}.button", self.marking);
        let pressed = action.map(|id| (member.as_str(), id));
        let most = self
            .limits
            .most_message()
            .unwrap_or(MOST_MATRIX_CONTENT_BYTES);
        let room = room_url(base, room);
        parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let line = (part.text(), part.html());
                let body = matrix(line, event, thread.as_deref(), seen, pressed);
                if body.len() > most {
                    return Err(Error::of(Kind::TooNarrow, vendor).sized(body.len(), most));
                }
                Ok(self.matrix_answer(&room, event, index, body))
            })
            .collect()
    }

    /// The requests that answer the Slack response URL `to` names with
    /// `parts`, as they are written, `buttons` under the last.
    fn slack_answer(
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
        self.few(parts.len())?;
        let last = parts.len().saturating_sub(1);
        parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let count = part.text().chars().count();
                if count > MOST_SLACK_SECTION_CHARS {
                    return Err(
                        Error::of(Kind::TooNarrow, vendor).sized(count, MOST_SLACK_SECTION_CHARS)
                    );
                }
                let line = Message::from_parts(part.text().to_owned(), None);
                let carried = Carried {
                    buttons: if index == last { &buttons[..] } else { &[] },
                    pressed: None,
                };
                self.answered(to, index, &line, seen, &carried)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
