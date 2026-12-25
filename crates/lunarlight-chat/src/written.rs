//! A line the caller wrote in the vendor's own markup, said about a
//! message posted.
//!
//! A [`note`](Target::note) is Markdown, written inert in the vendor's
//! markup. An application that writes that markup itself, with a writer
//! of its own that it holds to its own rules, has its line already: read
//! as Markdown it would be escaped once more and show its marks as text.
//! So such a line is posted as it is written, and the caller answers for
//! what it says and where it leads. It pings no one all the same, as the
//! vendor is told to ping none.

use lunarlight_http::{IdempotencyKey, Method, Request};
use lunarlight_markdown::chat::Message;

use crate::act::{segment, under};
use crate::answer::Posted;
use crate::error::{Error, Kind};
use crate::note::Noting;
use crate::target::{Target, Way};
use crate::thread::Text;
use crate::vendor::{MOST_DISCORD_CONTENT_CHARS, Vendor};

impl Target {
    /// The request that says `written`, a line already in Discord's
    /// markup, about `message`, as `noting` says, under `key` where the
    /// caller gives one, as a [`note`](Self::note) is sent under one. Its
    /// answer is read by [`read`](Self::read).
    ///
    /// The line is one message, posted as it is written: it is not read
    /// as Markdown, nothing in it is escaped, and it is never cut. A link
    /// in it leads where its markup says, which is the caller's to hold.
    /// It pings no one: Discord is told to ping none, whatever the line
    /// names (`allowed_mentions`). A line of nothing is Discord's to
    /// refuse.
    ///
    /// A Discord bot posts it into the thread the message is in or opened
    /// for [`Noting::InThread`], and for [`Noting::Quoting`] in the
    /// message's own channel as a reply to it
    /// (<https://discord.com/developers/docs/resources/message#create-message>),
    /// under a nonce drawn from `key`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot, and
    /// for [`Noting::InThreadAndChannel`], which Discord has not;
    /// [`Kind::BadId`] where `message` is another vendor's or has no id;
    /// [`Kind::Unthreaded`] for a line in a thread where `message` names
    /// none; [`Kind::TooNarrow`], with the [`sizes`](Error::sizes), where
    /// the line is longer than a message's content may be,
    /// [`MOST_DISCORD_CONTENT_CHARS`] characters or the target's own
    /// bound of a later message's text, or its request longer than the
    /// target's own bound of a whole message.
    pub fn note_written(
        &self,
        message: &Posted,
        written: &str,
        noting: Noting,
        key: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        let vendor = self.vendor;
        let (Way::Api { base, place, .. }, Vendor::Discord) = (&self.way, vendor) else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        let id = self.aimed(message)?;
        let channel = match noting {
            Noting::InThread => message
                .thread()
                .or_else(|| self.forum.then_some(id))
                .ok_or_else(|| Error::of(Kind::Unthreaded, vendor))?,
            Noting::Quoting => self.thread_of(message).unwrap_or(place),
            Noting::InThreadAndChannel => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        let narrow =
            |count: usize, most: usize| Error::of(Kind::TooNarrow, vendor).sized(count, most);
        let most = self
            .limits
            .most_rest()
            .unwrap_or(MOST_DISCORD_CONTENT_CHARS);
        let count = written.chars().count();
        if count > most {
            return Err(narrow(count, most));
        }
        let line = Text::of(&Message::from_parts(written.to_owned(), None));
        let body = self.note_body(&line, (id, id), noting, key);
        if let Some(most) = self.limits.most_message().filter(|most| body.len() > *most) {
            return Err(narrow(body.len(), most));
        }
        let path = format!("channels/{}/messages", segment(channel));
        let request = under(Method::Post, base, &path);
        let request = if key.is_some() {
            request.repeatable()
        } else {
            request
        };
        Ok(self.sent(request, Some(body)))
    }
}

#[cfg(test)]
mod tests;
