//! A one-line note said in reply to a message posted, in its thread where
//! the vendor threads.
//!
//! A note is what a caller says about a message after it was posted: that
//! what it told of changed, or was done. It is one message, in reply to
//! the message, so that whoever follows the message sees it, and it pings
//! no one.

use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::{IdempotencyKey, Method, Request};
use lunarlight_json::New;
use lunarlight_lines::Measure;
use lunarlight_markdown::chat::{Message, Part};
use lunarlight_secret::SecretText;

use crate::act::{segment, under};
use crate::answer::Posted;
use crate::error::{Error, Kind};
use crate::request::{MATRIX_MESSAGE, nonce, room_url};
use crate::target::{Target, Way};
use crate::thread::{Text, narrow, past};
use crate::vendor::Vendor;
use crate::write::{CARD_VERSION, block, card, matrix_notice, matrix_reply, status_counted};

/// The tag a Matrix note's transaction id is drawn under where the caller
/// gives no key, from the event it replies to and what it says.
const NOTE_TXN: &str = "lunarlight-chat/note/1";

/// How a note is said beside the message it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Noting {
    /// In the message's thread, seen by whoever follows it: Slack's
    /// `thread_ts`, the Discord thread the message is in or opened,
    /// Matrix's `m.thread`, a Teams reply chain, a Mastodon reply.
    InThread,
    /// In the message's thread and in its channel too: Slack's
    /// `reply_broadcast`.
    InThreadAndChannel,
    /// In the channel, quoting the message: a Discord reply, a Matrix
    /// reply outside any thread.
    Quoting,
}

impl Noting {
    /// Every way, in the order they are declared.
    pub const ALL: [Self; 3] = [Self::InThread, Self::InThreadAndChannel, Self::Quoting];

    /// The way's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::InThread => "in_thread",
            Self::InThreadAndChannel => "in_thread_and_channel",
            Self::Quoting => "quoting",
        }
    }
}

impl Target {
    /// The request that says `markdown` about `message`, as `noting`
    /// says, under `key` where the caller gives one and the vendor takes
    /// one, as a post's key is taken, so that a note sent again is taken
    /// once. Its answer is read by [`read`](Self::read).
    ///
    /// The note is one message, written inert as a post's text is and cut
    /// as a [`single`](Self::single) target cuts a post: ended with `…`
    /// where the rest was cut off. It pings no one.
    ///
    /// - Slack's Web API posts it with `thread_ts`, the message's own or,
    ///   for a reply, its thread's root, and for
    ///   [`Noting::InThreadAndChannel`] `reply_broadcast`
    ///   (<https://docs.slack.dev/reference/methods/chat.postMessage/>).
    /// - A Discord bot posts it into the thread the message is in or
    ///   opened, or for [`Noting::Quoting`] in the message's own channel
    ///   with a `message_reference` to it
    ///   (<https://discord.com/developers/docs/resources/message#create-message>),
    ///   under a nonce drawn from `key`.
    /// - Matrix sends a notice in reply to the message in the thread it is
    ///   the root of, or it is in, or for [`Noting::Quoting`] in reply to it
    ///   alone, under a transaction id of
    ///   `key` percent-encoded, or else drawn from the message and the
    ///   note (<https://spec.matrix.org/latest/client-server-api/#threading>).
    /// - A Teams bot replies in the message's reply chain with one Adaptive
    ///   Card of the note, so that it looks as the bot's posts and answers
    ///   do
    ///   (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads>).
    /// - Mastodon replies to the status, as the account's statuses are
    ///   written, under `key` as `Idempotency-Key`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target notes nothing this way: a
    /// webhook, ntfy, Gotify, Apprise; a way the vendor has not:
    /// a channel beside the thread but on Slack, a quote but on Discord's
    /// bot and Matrix, a thread for a Teams bot whose conversation names a
    /// message as `;messageid=`, a reply chain already;
    /// [`Kind::BadId`] where `message` is another vendor's or has no id;
    /// [`Kind::Unthreaded`] for a Discord note in a thread where `message`
    /// names none; [`Kind::Markdown`] and [`Kind::TooNarrow`] as a post's
    /// text.
    pub fn note(
        &self,
        message: &Posted,
        markdown: &str,
        noting: Noting,
        key: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        let unsupported = || Error::of(Kind::Unsupported, vendor);
        let id = self.aimed(message)?;
        let at = match (&self.way, vendor, noting) {
            // A bot whose conversation is a reply chain already opens none
            // under a message of its own, as `threaded` says.
            (Way::Api { base, place, .. }, Vendor::Teams, Noting::InThread)
                if !self.in_reply_chain() =>
            {
                NotedAt::Teams { base, place }
            }
            (
                Way::Api { base, .. },
                Vendor::Slack,
                Noting::InThread | Noting::InThreadAndChannel,
            ) => NotedAt::Slack { base },
            (Way::Api { base, place, .. }, Vendor::Discord, Noting::InThread | Noting::Quoting) => {
                NotedAt::Discord { base, place }
            }
            (Way::Api { base, place, .. }, Vendor::Matrix, Noting::InThread | Noting::Quoting) => {
                NotedAt::Matrix { base, place }
            }
            (Way::Server { base, .. }, Vendor::Mastodon, Noting::InThread) => {
                NotedAt::Mastodon { base }
            }
            _ => return Err(unsupported()),
        };
        let way = noting;
        let thread = match (vendor, way) {
            (Vendor::Discord, Noting::InThread) => Some(
                message
                    .thread()
                    .or_else(|| self.forum.then_some(id))
                    .ok_or_else(|| Error::of(Kind::Unthreaded, vendor))?,
            ),
            _ => None,
        };
        // A Slack or Matrix reply in a thread is noted in that thread, under
        // its root: neither threads a reply under a reply.
        let root = match vendor {
            Vendor::Slack | Vendor::Matrix => message.thread().unwrap_or(id),
            _ => id,
        };
        let about = (id, root);
        let text = self.noted(markdown, |text| self.note_body(text, about, way, key))?;
        let body = self.note_body(&text, about, way, key);
        let request = match at {
            NotedAt::Slack { base } => under(Method::Post, base, "chat.postMessage"),
            NotedAt::Discord { base, place } => {
                let channel = thread.or_else(|| self.thread_of(message)).unwrap_or(place);
                let path = format!("channels/{}/messages", segment(vendor, channel)?);
                let request = under(Method::Post, base, &path);
                if key.is_some() {
                    request.repeatable()
                } else {
                    request
                }
            }
            NotedAt::Matrix { base, place } => {
                let txn = match key {
                    Some(key) => segment(vendor, key.as_str())?,
                    None => Parts::new(Framing::BigEndian, NOTE_TXN)
                        .part(id)
                        .part(body.as_bytes())
                        .digest()
                        .half_hex(),
                };
                let url = format!("{}/send/{MATRIX_MESSAGE}/{txn}", room_url(base, place)?);
                Request::new(Method::Put, SecretText::plain(url)).repeatable()
            }
            NotedAt::Teams { base, place } => {
                let path = format!(
                    "v3/conversations/{}/replyChains/{}",
                    segment(vendor, place)?,
                    segment(vendor, id)?
                );
                under(Method::Post, base, &path)
            }
            NotedAt::Mastodon { base } => {
                let request = under(Method::Post, base, "api/v1/statuses");
                match key {
                    Some(key) => request.idempotent(key),
                    None => request,
                }
            }
        };
        Ok(self.sent(request, Some(body)))
    }

    /// `markdown` written in the vendor's markup as one message, cut and
    /// ended with `…` where it is longer than a message may be, measured as
    /// `sent` writes it.
    fn noted(&self, markdown: &str, sent: impl Fn(&Text) -> String) -> Result<Text, Error> {
        let vendor = self.vendor;
        let profile = vendor.profile().limits(self.limits.markdown_limits());
        let text = self.limits.most_rest().or_else(|| vendor.rest());
        let whole = self.limits.most_message().or_else(|| self.most_message());
        // The bound a note passes, its text's or its whole message's, as
        // how long it is and how long it may be.
        let over = |text_of: &Text| {
            past(text_of.size(vendor.measure()), text)
                .or_else(|| past(self.counted_note(text_of, &sent), whole))
        };
        let cut = profile
            .chunk_fitting(markdown, |message: &Message, part: Part| {
                part == Part::Later || over(&Text::of(message).ended()).is_none()
            })
            .map_err(|error| Error::unreadable(&error, vendor))?;
        // A cut is never of no part: no text is one empty part.
        let empty = Message::from_parts(String::new(), None);
        let first = Text::of(cut.first().unwrap_or(&empty));
        let text_of = if cut.len() > 1 { first.ended() } else { first };
        match over(&text_of) {
            Some((size, most)) => Err(narrow(vendor, size, most)),
            None => Ok(text_of),
        }
    }

    /// The size of a note of `text`, as its vendor counts a whole message:
    /// the bytes of the body `sent` writes, of UTF-16 for a Teams bot, as
    /// the Bot Framework counts them, and a Mastodon status in what a
    /// reader sees as characters, each web address as the server counts
    /// one.
    fn counted_note(&self, text: &Text, sent: impl Fn(&Text) -> String) -> usize {
        match self.vendor {
            Vendor::Mastodon => status_counted(self, text.body()),
            Vendor::Teams => Measure::Utf16.count(&sent(text)).saturating_mul(2),
            _ => sent(text).len(),
        }
    }

    /// The body of a note of `text` about the message `id`, in the thread
    /// whose root is `root`, as `noting` says, under `key`.
    pub(crate) fn note_body(
        &self,
        text: &Text,
        (id, root): (&str, &str),
        noting: Noting,
        key: Option<&IdempotencyKey>,
    ) -> String {
        let body: &str = &self.unclaimed(text.body());
        match (&self.way, self.vendor) {
            (Way::Api { place, .. }, Vendor::Slack) => {
                let mut members = vec![("channel", New::String(place))];
                if let Some(team) = &self.team {
                    members.push(("team_id", New::String(team)));
                }
                members.push(("thread_ts", New::String(root)));
                if noting == Noting::InThreadAndChannel {
                    members.push(("reply_broadcast", New::Bool(true)));
                }
                members.extend([
                    ("text", New::String(body)),
                    ("unfurl_links", New::Bool(false)),
                    ("unfurl_media", New::Bool(false)),
                ]);
                New::Object(members).compact()
            }
            (_, Vendor::Discord) => {
                let nonce = key.map(nonce);
                let mut members = vec![
                    ("content", New::String(body)),
                    (
                        "allowed_mentions",
                        New::Object(vec![("parse", New::Array(Vec::new()))]),
                    ),
                ];
                if noting == Noting::Quoting {
                    members.push((
                        "message_reference",
                        New::Object(vec![
                            ("message_id", New::String(id)),
                            ("fail_if_not_exists", New::Bool(false)),
                        ]),
                    ));
                }
                if let Some(nonce) = &nonce {
                    members.push(("nonce", New::String(nonce)));
                    members.push(("enforce_nonce", New::Bool(true)));
                }
                New::Object(members).compact()
            }
            (_, Vendor::Matrix) => {
                let thread = match noting {
                    Noting::Quoting => None,
                    Noting::InThread | Noting::InThreadAndChannel => Some((root, true)),
                };
                matrix_notice(body, text.html(), matrix_reply(id, thread), None)
            }
            (_, Vendor::Teams) => New::Object(vec![
                ("type", New::String("message")),
                (
                    "attachments",
                    New::Array(vec![card(
                        vec![block(body)],
                        None,
                        Vec::new(),
                        CARD_VERSION,
                    )]),
                ),
            ])
            .compact(),
            _ => {
                let statuses = &self.statuses;
                let mut members = vec![("status", New::String(body))];
                if let Some(language) = statuses.language_code() {
                    members.push(("language", New::String(language)));
                }
                if let Some(warning) = statuses.content_warning() {
                    members.push(("spoiler_text", New::String(warning)));
                }
                members.push(("visibility", New::String(statuses.seen_by().name())));
                members.push(("in_reply_to_id", New::String(id)));
                New::Object(members).compact()
            }
        }
    }
}

/// Where a note is sent: the API's or the server's base, and the channel,
/// the room or the conversation, of a target that notes.
#[derive(Clone, Copy)]
enum NotedAt<'t> {
    Slack { base: &'t str },
    Discord { base: &'t str, place: &'t str },
    Matrix { base: &'t str, place: &'t str },
    Teams { base: &'t str, place: &'t str },
    Mastodon { base: &'t str },
}

#[cfg(test)]
mod tests;
