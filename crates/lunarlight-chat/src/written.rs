//! A line the caller wrote in the vendor's own markup, said about a
//! message posted.
//!
//! A [`note`](Target::note) is Markdown, written inert in the vendor's
//! markup. An application that writes that markup itself, with a writer
//! of its own that it holds to its own rules, has its line already: read
//! as Markdown it would be escaped once more and show its marks as text.
//! So such a line is posted as it is written, and the caller answers for
//! what it says and where it leads. On Discord and Matrix it pings no one
//! all the same, as the vendor is told to ping none; Slack is told no such
//! thing, so whom a line to Slack mentions is the caller's to answer for
//! too.
//!
//! What a line is written in is its vendor's: Discord's markup or Slack's
//! `mrkdwn` is the text itself, and a Matrix room shows a plain body with
//! its HTML beside it. A [`Written`] holds both, so one call says either.

use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::{IdempotencyKey, Method, Request};
use lunarlight_markdown::chat::Message;
use lunarlight_secret::SecretText;

use crate::act::{segment, under};
use crate::answer::Posted;
use crate::error::{Error, Kind};
use crate::note::Noting;
use crate::request::{MATRIX_MESSAGE, room_url};
use crate::target::{Target, Way};
use crate::thread::Text;
use crate::vendor::{MOST_DISCORD_CONTENT_CHARS, MOST_SLACK_TEXT_CHARS, Vendor};
use crate::write::{matrix_notice, matrix_reply};

/// The tag a written line's Matrix transaction id is drawn under where the
/// caller gives no key, from the event it replies to and the content it is
/// sent as.
const WRITTEN_TXN: &str = "lunarlight-chat/written/1";

/// A line already written as its vendor shows one: its text, in Discord's
/// or Slack's markup, in the Markdown of a Teams card or as a Matrix
/// message's plain body, and beside it
/// the HTML a Matrix room shows where the line has markup.
///
/// A text alone is a line too, so a call that takes one takes a `&str`,
/// or a `&String`.
///
/// ```
/// use lunarlight_chat::Written;
///
/// let line = Written::new("ann reran it").with_html("<b>ann</b> reran it");
/// assert_eq!(line.text(), "ann reran it");
/// assert_eq!(line.html(), Some("<b>ann</b> reran it"));
/// assert_eq!(Written::from("done").html(), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Written<'a> {
    text: &'a str,
    html: Option<&'a str>,
}

impl<'a> Written<'a> {
    /// The line `text`, with no HTML beside it.
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self { text, html: None }
    }

    /// The same line, shown as `html` where its vendor shows HTML: a
    /// Matrix room, beside the text as its plain body.
    #[must_use]
    pub const fn with_html(self, html: &'a str) -> Self {
        Self {
            html: Some(html),
            ..self
        }
    }

    /// The line's text.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }

    /// The HTML beside it, where it has any.
    #[must_use]
    pub const fn html(&self) -> Option<&'a str> {
        self.html
    }
}

impl<'a> From<&'a str> for Written<'a> {
    fn from(text: &'a str) -> Self {
        Self::new(text)
    }
}

impl<'a> From<&'a String> for Written<'a> {
    fn from(text: &'a String) -> Self {
        Self::new(text)
    }
}

impl Target {
    /// The request that says `written`, a line already in the vendor's
    /// markup, about `message`, as `noting` says, under `key` where the
    /// caller gives one, as a [`note`](Self::note) is sent under one. Its
    /// answer is read by [`read`](Self::read).
    ///
    /// The line is one message, posted as it is written: it is not read
    /// as Markdown, nothing in it is escaped, and it is never cut. A link
    /// in it leads where its markup says, which is the caller's to hold.
    /// It pings no one on Discord and Matrix: the vendor is told to ping
    /// none, whatever the line names. A line of nothing is the vendor's to
    /// refuse.
    ///
    /// - Slack's Web API posts the text as `mrkdwn` with `thread_ts`, the
    ///   message's own or, for a reply, its thread's root, and for
    ///   [`Noting::InThreadAndChannel`] `reply_broadcast`
    ///   (<https://docs.slack.dev/reference/methods/chat.postMessage/>).
    ///   Slack reads no plain name as a mention, and takes no word to ping
    ///   none, so a mention written in Slack's own form, `<@U…>` or
    ///   `<!channel>`, pings: a line that quotes what others wrote is
    ///   escaped by who writes it. Slack takes no key, and shows no HTML,
    ///   so a line with any is refused.
    /// - A Discord bot posts the text into the thread the message is in
    ///   or opened for [`Noting::InThread`], and for [`Noting::Quoting`]
    ///   in the message's own channel as a reply to it
    ///   (<https://discord.com/developers/docs/resources/message#create-message>),
    ///   under a nonce drawn from `key`, with `allowed_mentions` naming
    ///   none. Discord shows no HTML, so a line with any is refused.
    /// - Matrix sends the notice a note is, the text its body and the
    ///   HTML beside it: in reply to the message in the thread it is the
    ///   root of, or it is in, or for [`Noting::Quoting`] in reply to it
    ///   alone, its `m.mentions` naming none
    ///   (<https://spec.matrix.org/latest/client-server-api/#mnotice>),
    ///   under a transaction id of `key` percent-encoded, or else drawn
    ///   from the message and the content.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not Slack's Web API, a
    /// Discord bot or a Matrix room, for a way its vendor has not,
    /// [`Noting::InThreadAndChannel`] but on Slack and
    /// [`Noting::Quoting`] on it, and for a Slack or a Discord line with
    /// HTML;
    /// [`Kind::BadId`] where `message` is another vendor's or has no id;
    /// [`Kind::Unthreaded`] for a Discord line in a thread where `message`
    /// names none; [`Kind::TooNarrow`], with the [`sizes`](Error::sizes),
    /// where a line is longer than a message's text may be, on Discord
    /// [`MOST_DISCORD_CONTENT_CHARS`] characters and on Slack
    /// [`MOST_SLACK_TEXT_CHARS`], or the target's own bound of a later
    /// message's text, or the request, or a Matrix event's content, longer
    /// than a whole message may be: the target's own bound, or else for
    /// Matrix
    /// [`MOST_MATRIX_CONTENT_BYTES`](crate::MOST_MATRIX_CONTENT_BYTES).
    pub fn note_written<'w>(
        &self,
        message: &Posted,
        written: impl Into<Written<'w>>,
        noting: Noting,
        key: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        let written = written.into();
        match (&self.way, vendor) {
            (Way::Api { base, .. }, Vendor::Slack) => {
                self.slack_written(base, message, written, noting)
            }
            (Way::Api { base, place, .. }, Vendor::Discord) => self.discord_written(
                (base.as_str(), place.as_str()),
                message,
                written,
                noting,
                key,
            ),
            (Way::Api { base, place, .. }, Vendor::Matrix) => {
                self.matrix_written(&room_url(base, place)?, message, written, noting, key)
            }
            _ => Err(Error::of(Kind::Unsupported, vendor)),
        }
    }

    /// The request Slack's Web API at `base` says `written` with.
    fn slack_written(
        &self,
        base: &str,
        message: &Posted,
        written: Written<'_>,
        noting: Noting,
    ) -> Result<Request, Error> {
        if written.html.is_some() || noting == Noting::Quoting {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        let id = self.aimed(message)?;
        // A reply is answered in its thread, under the root: Slack threads
        // no reply under a reply.
        let root = message.thread().unwrap_or(id);
        let line = self.held_line(written.text, MOST_SLACK_TEXT_CHARS)?;
        let body = self.held_body(self.note_body(&line, (id, root), noting, None))?;
        Ok(self.sent(under(Method::Post, base, "chat.postMessage"), Some(body)))
    }

    /// `line` as the text of one message, held to the target's own bound of
    /// a later message's text, or else to `most` characters.
    fn held_line(&self, line: &str, most: usize) -> Result<Text, Error> {
        let most = self.limits.most_rest().unwrap_or(most);
        let count = line.chars().count();
        if count > most {
            return Err(Error::of(Kind::TooNarrow, self.vendor).sized(count, most));
        }
        Ok(Text::of(&Message::from_parts(line.to_owned(), None)))
    }

    /// `body`, held to the target's own bound of a whole message where it
    /// sets one.
    fn held_body(&self, body: String) -> Result<String, Error> {
        match self.limits.most_message() {
            Some(most) if body.len() > most => {
                Err(Error::of(Kind::TooNarrow, self.vendor).sized(body.len(), most))
            }
            _ => Ok(body),
        }
    }

    /// The request a Discord bot of the API at `base`, posting to `place`,
    /// says `written` with.
    fn discord_written(
        &self,
        (base, place): (&str, &str),
        message: &Posted,
        written: Written<'_>,
        noting: Noting,
        key: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        let vendor = self.vendor;
        if written.html.is_some() {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let id = self.aimed(message)?;
        let channel = match noting {
            Noting::InThread => message
                .thread()
                .or_else(|| self.forum.then_some(id))
                .ok_or_else(|| Error::of(Kind::Unthreaded, vendor))?,
            Noting::Quoting => self.thread_of(message).unwrap_or(place),
            Noting::InThreadAndChannel => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        let line = self.held_line(written.text, MOST_DISCORD_CONTENT_CHARS)?;
        let body = self.held_body(self.note_body(&line, (id, id), noting, key))?;
        let path = format!("channels/{}/messages", segment(vendor, channel)?);
        let request = under(Method::Post, base, &path);
        let request = if key.is_some() {
            request.repeatable()
        } else {
            request
        };
        Ok(self.sent(request, Some(body)))
    }

    /// The request that says `written` to the Matrix room at the URL
    /// `room`.
    fn matrix_written(
        &self,
        room: &str,
        message: &Posted,
        written: Written<'_>,
        noting: Noting,
        key: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        let vendor = self.vendor;
        let id = self.aimed(message)?;
        // A reply in a thread is answered in that thread, under its root:
        // Matrix threads no reply under a reply.
        let thread = match noting {
            Noting::InThread => Some((message.thread().unwrap_or(id), true)),
            Noting::Quoting => None,
            Noting::InThreadAndChannel => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        let content = matrix_notice(written.text, written.html, matrix_reply(id, thread), None);
        let most = self.limits.most_message().or_else(|| self.most_message());
        if let Some(most) = most.filter(|most| content.len() > *most) {
            return Err(Error::of(Kind::TooNarrow, vendor).sized(content.len(), most));
        }
        let txn = match key {
            Some(key) => segment(vendor, key.as_str())?,
            None => Parts::new(Framing::BigEndian, WRITTEN_TXN)
                .part(id)
                .part(content.as_bytes())
                .digest()
                .half_hex(),
        };
        let url = format!("{room}/send/{MATRIX_MESSAGE}/{txn}");
        let request = Request::new(Method::Put, SecretText::plain(url)).repeatable();
        Ok(self.sent(request, Some(content)))
    }
}

#[cfg(test)]
mod tests;
