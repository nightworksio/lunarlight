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

use lunarlight_http::{Request, Response};
use lunarlight_json::Node;

use super::{Command, Context, Inbox, Press, Reply, Taking, To};
use crate::act::{matrix_absent, segment};
use crate::answer::shaped;
use crate::button::word;
use crate::error::{Error, Kind};
use crate::history::{MOST_PAGE_BYTES, at, text_at};
use crate::request::{MATRIX_MESSAGE, room_url};
use crate::target::{Target, Way};
use crate::vendor::Vendor;
use crate::write::MATRIX_THREAD;

impl Target {
    /// The request that reads the message the Matrix command `command`
    /// replies to, from the room it was given in, which
    /// [`Inbox::read_press`] reads the action it presses from. It reads at
    /// most [`MOST_PAGE_BYTES`], as a message read back does.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room's API
    /// or `command` is another service's; [`Kind::BadId`] where the
    /// command replies to no message.
    pub fn pressed_answer(&self, command: &Command) -> Result<Request, Error> {
        let vendor = self.vendor;
        let (Way::Api { base, .. }, Vendor::Matrix, To::Matrix { room, .. }) =
            (&self.way, vendor, &command.reply.to)
        else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        let answer = command
            .replies_to()
            .ok_or_else(|| Error::of(Kind::BadId, vendor))?;
        let url = format!("{}/event/{}", room_url(base, room), segment(answer));
        Ok(self.reading(url, MOST_PAGE_BYTES))
    }
}

impl Inbox {
    /// The press `command` is, as `response`, the answer to the request
    /// [`pressed_answer`](Target::pressed_answer) wrote for it through
    /// `target`, says: the action the message it replies to carries,
    /// under the target's marking, pressed by the member who gave the
    /// command, where that message is an answer the inbox's own user
    /// sent. Its [`message`](Press::message) is that answer, and its
    /// reply goes in the answer's thread, or one opened under it.
    ///
    /// None where the message is gone or redacted, is another user's, or
    /// carries no action: the command presses nothing.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix, the target's
    /// and the command's too; [`Kind::BadId`] where the inbox knows its
    /// user by localpart alone, which [`owned_by`](Self::owned_by) tells
    /// it, or the command replies to no message; as
    /// [`read`](Target::read) for a refusal; and [`Kind::Refused`] with
    /// the status for an answer that is not read: longer than
    /// [`MOST_PAGE_BYTES`], not JSON, with a member named twice, or of
    /// another event or room than was asked for.
    pub fn read_press(
        &self,
        target: &Target,
        command: &Command,
        response: &Response,
    ) -> Result<Option<Press>, Error> {
        let Taking::Matrix { own, .. } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, self.vendor()));
        };
        let (Vendor::Matrix, To::Matrix { room, event, .. }) = (target.vendor, &command.reply.to)
        else {
            return Err(Error::of(Kind::Unsupported, target.vendor));
        };
        let bad_id = || Error::of(Kind::BadId, Vendor::Matrix);
        let own = own.id().ok_or_else(bad_id)?;
        let answer = command.replies_to().ok_or_else(bad_id)?;
        if !response.succeeded()
            && target
                .refusal(response)
                .is_some_and(|refused| matrix_absent(&refused))
        {
            return Ok(None);
        }
        let member = format!("{}.button", target.marking);
        let pressed = target.listing(response, |found| {
            if text_at(found, "event_id") != Some(answer)
                || text_at(found, "room_id").is_some_and(|named| named != room)
            {
                return None;
            }
            Some(carried(found, own, &member))
        })?;
        Ok(pressed.map(|(action, thread)| Press {
            action,
            value: None,
            message: Some(answer.to_owned()),
            place: room.clone(),
            user: command.user.clone(),
            reply: Reply {
                to: To::Matrix {
                    room: room.clone(),
                    event: event.clone(),
                    thread: Some(thread.unwrap_or_else(|| answer.to_owned())),
                },
            },
            context: Context::default(),
        }))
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
