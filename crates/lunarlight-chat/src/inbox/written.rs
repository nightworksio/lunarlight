//! An answer the caller wrote as a Matrix room shows one, and the place
//! of an answer the caller kept.
//!
//! [`Target::answer`] takes Markdown and writes it inert. An application
//! that writes a room's HTML itself, with a writer of its own that it
//! holds to its own rules, has its messages already, each a line
//! [`Written`]. So they are sent as they are written, in the place and
//! under the transaction ids an answer in Markdown is, and the caller
//! answers for what they say.
//!
//! A command read is answered through its [`Reply`]. An application that
//! answers later than it read, from another process or after a restart,
//! keeps the room, the event and the thread, and makes the reply of them
//! again.

use lunarlight_http::Request;

use super::reply::{MOST_ANSWER_PARTS, matrix, matrix_buttons};
use super::{Reply, Seen, To};
use crate::answer::shaped;
use crate::button::Button;
use crate::error::{Error, Kind};
use crate::request::room_url;
use crate::target::{Target, Way, room_id};
use crate::vendor::{MOST_MATRIX_CONTENT_BYTES, Vendor};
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
}

impl Target {
    /// The requests that answer `reply` with `parts`, each a message
    /// already written as a Matrix room shows one, seen as `seen` says, in
    /// order.
    ///
    /// Each part is one notice, sent as it is written: it is not read as
    /// Markdown, nothing in it is escaped, and it is never cut. It is
    /// sent where an [`answer`](Self::answer) in Markdown is, in reply to
    /// the command, in its thread or one opened under it, and under the
    /// transaction id of the answer's message of the same index, so that
    /// an answer sent again is the same message. It names no one to ping.
    /// An answer of no part is no request.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `reply` is not a Matrix room's or the
    /// target is not a Matrix room's API; [`Kind::TooManyParts`], with the
    /// [`sizes`](Error::sizes), for more than [`MOST_ANSWER_PARTS`];
    /// [`Kind::TooNarrow`], with the sizes, where a part's content is
    /// longer than the target's
    /// [`Limits::message`](crate::Limits::message), or else
    /// [`MOST_MATRIX_CONTENT_BYTES`].
    pub fn answer_written(
        &self,
        reply: &Reply,
        parts: &[Written<'_>],
        seen: Seen,
    ) -> Result<Vec<Request>, Error> {
        self.answer_written_with(reply, parts, seen, &[])
    }

    /// The requests that answer `reply` as
    /// [`answer_written`](Self::answer_written) does, each message
    /// carrying the id of the one action among `buttons`, as an
    /// [`answer_with`](Self::answer_with) carries it: a reply to one of
    /// them presses it.
    ///
    /// A part is sent as it is written, so a link is the part's own to
    /// write, and a button that is one is refused.
    ///
    /// # Errors
    ///
    /// As [`answer_written`](Self::answer_written)'s, each part measured
    /// with the action it carries; [`Kind::TooManyButtons`] for a second
    /// action, and [`Kind::Unsupported`] for an action that carries a
    /// value or asks to be confirmed, and for a link.
    pub fn answer_written_with(
        &self,
        reply: &Reply,
        parts: &[Written<'_>],
        seen: Seen,
        buttons: &[Button],
    ) -> Result<Vec<Request>, Error> {
        let vendor = self.vendor;
        let unsupported = || Error::of(Kind::Unsupported, vendor);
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
        if parts.len() > MOST_ANSWER_PARTS {
            return Err(Error::of(Kind::TooManyParts, vendor).sized(parts.len(), MOST_ANSWER_PARTS));
        }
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
}

#[cfg(test)]
mod tests;
