//! A reply to one of a Matrix bot's own answers, read as a press of the
//! action the answer carries.
//!
//! Matrix has no buttons. An answer that offers an action carries its id
//! ([`Target::answer_with`]), and a member presses it by giving a command
//! in reply to that answer. The command says which answer and no more, so
//! the answer is read back from the room, and the action is the one it
//! carries.
//!
//! Anyone in a room may write a message that carries such a member, so
//! the answer is believed only where the inbox's own user sent it, by its
//! whole id. Which words press, and whether they press this action, is
//! the caller's to say: it asks for the answer where the command it read
//! is one that presses.
//!
//! The answer is read over the network, so a caller may keep the command
//! and read it from another process or after a restart. So what asks is a
//! [`Pressing`], made of the command read or of what was kept of it.

use lunarlight_http::{Request, Response};
use lunarlight_json::Node;

use super::{Command, Context, Inbox, Press, Reply, Taking, To, user_id};
use crate::act::{matrix_absent, segment};
use crate::answer::shaped;
use crate::button::word;
use crate::error::{Error, Kind};
use crate::history::{MOST_PAGE_BYTES, at, text_at};
use crate::request::{MATRIX_MESSAGE, room_url};
use crate::target::Target;
use crate::vendor::Vendor;
use crate::write::MATRIX_THREAD;

/// A member's message in a Matrix room that replies to another, and so
/// presses the action that one carries where it is an answer of the bot's.
///
/// ```
/// use lunarlight_chat::{Pressing, Reply};
///
/// // What was kept of a command: its place, its reply's event and thread,
/// // the message it replies to and the member who gave it.
/// let reply = Reply::kept("!room:example.org", "$yes:example.org", None)?;
/// let pressing = Pressing::kept(&reply, "$answer:example.org", "@ann:example.org")?;
/// assert_eq!(pressing.answer(), "$answer:example.org");
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressing {
    room: String,
    event: String,
    answer: String,
    user: String,
}

impl Pressing {
    /// What the Matrix command `command`, as an inbox read it, may press:
    /// the message it [`replies_to`](Command::replies_to), by the member
    /// who gave it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `command` is another service's, and
    /// [`Kind::BadId`] where it replies to no message.
    pub fn of(command: &Command) -> Result<Self, Error> {
        let answer = command.replies_to().unwrap_or_default();
        Self::kept(command.reply(), answer, command.user())
    }

    /// What the message `reply` answers may press, as a command read named
    /// them and the caller kept them: the message `answer`, which it
    /// replies to, by the member `user`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `reply` is another service's than
    /// Matrix; [`Kind::BadId`] where `answer` is not written as an event's
    /// id is, or `user` as a user's.
    pub fn kept(reply: &Reply, answer: &str, user: &str) -> Result<Self, Error> {
        let To::Matrix { room, event, .. } = &reply.to else {
            return Err(Error::of(Kind::Unsupported, reply.vendor()));
        };
        if !shaped(Vendor::Matrix, answer) || !user_id(user) {
            return Err(Error::of(Kind::BadId, Vendor::Matrix));
        }
        Ok(Self {
            room: room.clone(),
            event: event.clone(),
            answer: answer.to_owned(),
            user: user.to_owned(),
        })
    }

    /// The message it replies to, which is read back.
    #[must_use]
    pub fn answer(&self) -> &str {
        &self.answer
    }

    /// The member who gave it.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }
}

impl Target {
    /// The request that reads the message `pressing` replies to, from the
    /// room it was given in, which [`Inbox::read_press`] reads the action
    /// it presses from. It reads at most [`MOST_PAGE_BYTES`], as a message
    /// read back does.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room's API.
    pub fn pressed_answer(&self, pressing: &Pressing) -> Result<Request, Error> {
        let (Some(base), Vendor::Matrix) = (self.api_base(), self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = format!(
            "{}/event/{}",
            room_url(base, &pressing.room)?,
            segment(self.vendor, &pressing.answer)?
        );
        Ok(self.reading(url, MOST_PAGE_BYTES))
    }

    /// The press `pressing` is, as [`Inbox::read_press`] reads it, for a
    /// caller that has no inbox, as it takes its commands some other way:
    /// where the message it replies to is an answer that `own` sent, the id
    /// of the user this target posts as, which
    /// [`read_whoami`](Self::read_whoami) reads.
    ///
    /// An action is believed on that user's word alone, so `own` is never
    /// one a message names: anybody can send a message that carries an
    /// action.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room's;
    /// [`Kind::BadId`] where `own` is not written as a user's id is; and as
    /// [`Inbox::read_press`] for the answer.
    pub fn read_pressed(
        &self,
        own: &str,
        pressing: &Pressing,
        response: &Response,
    ) -> Result<Option<Press>, Error> {
        if self.vendor != Vendor::Matrix {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        if !user_id(own) {
            return Err(Error::of(Kind::BadId, Vendor::Matrix));
        }
        let Pressing {
            room,
            event,
            answer,
            user,
        } = pressing;
        if !response.succeeded()
            && self
                .refusal(response)
                .is_some_and(|refused| matrix_absent(&refused))
        {
            return Ok(None);
        }
        let member = format!("{}.button", self.marking);
        let pressed = self.listing(response, |found| {
            if text_at(found, "event_id") != Some(answer.as_str())
                || text_at(found, "room_id").is_some_and(|named| named != room)
            {
                return None;
            }
            Some(carried(found, own, &member))
        })?;
        Ok(pressed.map(|(action, thread)| Press {
            action,
            value: None,
            message: Some(answer.clone()),
            place: room.clone(),
            user: user.clone(),
            reply: Reply {
                to: To::Matrix {
                    room: room.clone(),
                    event: event.clone(),
                    thread: Some(thread.unwrap_or_else(|| answer.clone())),
                },
            },
            context: Context::default(),
        }))
    }
}

impl Inbox {
    /// The press `pressing` is, as `response`, the answer to the request
    /// [`pressed_answer`](Target::pressed_answer) wrote for it through
    /// `target`, says: the action the message it replies to carries,
    /// under the target's marking, pressed by the member who replied,
    /// where that message is an answer the inbox's own user
    /// sent. Its [`message`](Press::message) is that answer, and its
    /// reply goes in the answer's thread, or one opened under it.
    ///
    /// None where the message is gone or redacted, is another user's, or
    /// carries no action: the reply presses nothing.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix, the target's
    /// too; [`Kind::BadId`] where the inbox knows its
    /// user by localpart alone, which [`owned_by`](Self::owned_by) tells
    /// it; as [`read`](Target::read) for a refusal; and [`Kind::Refused`] with
    /// the status for an answer that is not read: longer than
    /// [`MOST_PAGE_BYTES`], not JSON, with a member named twice, or of
    /// another event or room than was asked for.
    pub fn read_press(
        &self,
        target: &Target,
        pressing: &Pressing,
        response: &Response,
    ) -> Result<Option<Press>, Error> {
        let Taking::Matrix { own, .. } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, self.vendor()));
        };
        // A localpart alone is no id, and none is refused as one is.
        target.read_pressed(own.id().unwrap_or_default(), pressing, response)
    }
}

/// The action the message `found` carries as its content's member
/// `member`, and the thread it is in, where it is a message `own` sent
/// that carries one: an id as a button's is, one word of any script no
/// longer than a Matrix answer carries
/// ([`Vendor::most_button_id`]), so every id an answer is given is read
/// back, and nothing else is.
fn carried(found: &Node<'_>, own: &str, member: &str) -> Option<(String, Option<String>)> {
    if text_at(found, "type") != Some(MATRIX_MESSAGE) || text_at(found, "sender") != Some(own) {
        return None;
    }
    let content = at(found, "content")?;
    let action =
        text_at(&content, member).filter(|id| word(id, Vendor::Matrix.most_button_id()))?;
    let thread = at(&content, "m.relates_to")
        .filter(|relation| text_at(relation, "rel_type") == Some(MATRIX_THREAD))
        .and_then(|relation| text_at(&relation, "event_id"))
        .filter(|root| shaped(Vendor::Matrix, root));
    Some((action.to_owned(), thread.map(ToOwned::to_owned)))
}

#[cfg(test)]
mod tests;
