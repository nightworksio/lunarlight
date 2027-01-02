//! A vendor's answer, read as the message posted or as the refusal it
//! names.
//!
//! A vendor answers a message it took with its id, or with nothing more
//! than a success through a webhook, and a refusal with a body of its own
//! making. What is read of that body is the id, or the vendor's own code
//! for the refusal and the wait it asks for, never the rest of its words
//! but as an excerpt with every credential withheld: a vendor's message may
//! repeat what it was sent.

use std::time::Duration;

use lunarlight_http::MediaReading;
use lunarlight_http::call::MOST_SAID;
use lunarlight_http::{Refusal as ServiceRefusal, Response, is_segment_value};
use lunarlight_json::{Document, Limits, Node, Options, Step, Unit, Value, parse_object};
use lunarlight_slack::Refusal;
use lunarlight_withheld::Quoted;

use crate::act::escaped;
use crate::error::{Error, Kind};
use crate::mention::slack_id;
use crate::post::web;
use crate::target::{Target, Way, snowflake};
use crate::vendor::{MATRIX_TO, Vendor};

/// The most bytes of an answer that are read.
///
/// Slack and Discord answer a message they took with the whole message
/// again: its text, its blocks or embeds, its buttons and its metadata,
/// each letter outside ASCII perhaps written as an escape of six bytes, or
/// of twelve. So the answer to a post is longer than the post, and its
/// bound holds the longest message either takes, as
/// [`MOST_DELIVERY_BYTES`](crate::MOST_DELIVERY_BYTES) holds one a press
/// repeats. A longer answer is read as one with nothing in it.
pub const MOST_ANSWER_BYTES: usize = 1024 * 1024;
/// The most bytes of a message's id that is kept: an id longer than this,
/// or not written as its vendor writes one, is not kept, and the message is
/// posted all the same.
pub const MOST_ID_BYTES: usize = 255;
/// The most bytes of a vendor's code for a refusal that is kept.
pub const MOST_CODE: usize = 64;
/// The most bytes of the scopes Slack says a token lacks that are kept:
/// a handful of scopes, each a few words, parted by commas.
pub const MOST_NEEDED_BYTES: usize = 256;

/// How deep an answer is read. Every member read is at most two objects
/// below the top, and the message an answer repeats nests its blocks below
/// them, as one in a page of history does.
const MOST_DEPTH: usize = 64;

/// Discord's codes of a channel or a webhook that is not there: `10003`,
/// `Unknown Channel`, and `10015`, `Unknown Webhook`
/// (<https://discord.com/developers/docs/topics/opcodes-and-status-codes#json-json-error-codes>).
const DISCORD_GONE: [&str; 2] = ["10003", "10015"];
/// Discord's codes of a bot that may not post there: `50001`, `Missing
/// Access`, and `50013`, `Missing Permissions` (same page).
const DISCORD_AUTH: [&str; 2] = ["50001", "50013"];
/// Discord's code of a request too large, `40005` (same page).
const DISCORD_LARGE: &str = "40005";
/// Matrix's codes of a token not taken or a room the account may not post
/// to (<https://spec.matrix.org/latest/client-server-api/#standard-error-response>).
const MATRIX_AUTH: [&str; 3] = ["M_FORBIDDEN", "M_MISSING_TOKEN", "M_UNKNOWN_TOKEN"];
/// The Bot Framework's codes of a conversation a bot can post to no more:
/// one that is not there, one the bot was taken out of, and one whose
/// person blocked the bot
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/build-conversational-capability#status-codes-from-bot-conversational-apis>).
const TEAMS_GONE: [&str; 3] = [
    "ConversationNotFound",
    "BotNotInConversationRoster",
    "ConversationBlockedByUser",
];
/// The status a Teams bot is answered where its request met another at
/// once, which Microsoft says to send again (same page).
const PRECONDITION_FAILED: u16 = 412;
/// The statuses an Apprise API answers where it keeps no configuration
/// under the key: `404`, and `204` from a server up to version 1.2, which is
/// no success, as nobody was notified
/// (<https://github.com/caronc/apprise-api#api-response-codes>).
const NO_CONTENT: u16 = 204;
const NOT_FOUND: u16 = 404;
/// The status an Apprise API answers a body longer than it takes with (same
/// page).
const FIELDS_TOO_LARGE: u16 = 431;

/// A message a vendor took: the vendor, its id for the message where it
/// gives one, and where the message can be read, where that is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posted {
    vendor: Vendor,
    id: Option<String>,
    permalink: Option<String>,
    /// The thread the message is in, where the vendor names one apart from
    /// the channel it was posted to: a Discord forum post's thread, or the
    /// thread a Discord message was posted into.
    thread: Option<String>,
    /// The Slack channel the message is in, by the id Slack answered with.
    channel: Option<String>,
    /// The id a Mastodon server gave in a shape of its own.
    unusual: Option<String>,
}

impl Posted {
    /// The message of `vendor` whose id is `id`, as an earlier answer gave
    /// it and the caller kept it, for a thread that is carried on later.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `id` is not written as `vendor` writes a
    /// message's id, or is `.` or `..`, which a URL's path reads as a step
    /// and not as a name.
    pub fn kept(vendor: Vendor, id: &str) -> Result<Self, Error> {
        if !shaped(vendor, id) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        Ok(Self {
            vendor,
            id: Some(id.to_owned()),
            permalink: None,
            thread: None,
            channel: None,
            unusual: None,
        })
    }

    /// The message whose id is `id`, in the thread `thread`, as an
    /// earlier answer gave them and the caller kept them. On Discord, a
    /// forum post, or a message posted into a thread, which is edited,
    /// deleted and answered in that thread and not in the channel it was
    /// posted to. On Slack and Matrix, a reply in the thread of the message
    /// `thread`, its root, under which a note about it is said, since
    /// neither threads a reply under a reply.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `vendor` threads no message apart from its
    /// channel, Discord, Slack and Matrix alone doing so, or where `id` or
    /// `thread` is not written as the vendor writes an id.
    pub fn kept_in_thread(vendor: Vendor, id: &str, thread: &str) -> Result<Self, Error> {
        let threads = matches!(vendor, Vendor::Discord | Vendor::Slack | Vendor::Matrix);
        if !threads || !shaped(vendor, thread) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        Ok(Self {
            thread: Some(thread.to_owned()),
            ..Self::kept(vendor, id)?
        })
    }

    /// The Mastodon status whose id is `id`, in whatever shape its server
    /// gave it, as an earlier answer's [`id`](Self::id) or
    /// [`unusual_id`](Self::unusual_id) did and the caller kept it. One
    /// written as Mastodon writes it is the status [`kept`](Self::kept)
    /// makes; any other can be
    /// [replied to](crate::WrittenStatus::replying_to) and no more.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `id` is empty or longer than
    /// [`MOST_ID_BYTES`].
    pub fn kept_unusual(id: &str) -> Result<Self, Error> {
        let vendor = Vendor::Mastodon;
        if shaped(vendor, id) {
            return Self::kept(vendor, id);
        }
        if !bounded(id) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        Ok(Self {
            vendor,
            id: None,
            permalink: None,
            thread: None,
            channel: None,
            unusual: Some(id.to_owned()),
        })
    }

    /// The message of `vendor` whose id is `id`, found where it can be
    /// read at `permalink`.
    pub(crate) const fn found(vendor: Vendor, id: String, permalink: Option<String>) -> Self {
        Self {
            vendor,
            id: Some(id),
            permalink,
            thread: None,
            channel: None,
            unusual: None,
        }
    }

    /// The same message, a reply in the thread of the message `root`.
    pub(crate) fn replying_in(self, root: Option<&str>) -> Self {
        Self {
            thread: root.map(ToOwned::to_owned),
            ..self
        }
    }

    /// The vendor that took it.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        self.vendor
    }

    /// The vendor's id for the message: Slack's timestamp through its Web
    /// API, Discord's snowflake, Matrix's event id, Mastodon's status id,
    /// a Teams bot's activity id, ntfy's and Gotify's notice id; nothing
    /// from an Apprise API or through a webhook but Discord's, which answer with none, or where
    /// the id is not written as the vendor writes one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The id a Mastodon server gave a status that landed, as the server
    /// wrote it, where that is not how Mastodon writes one: a number, or a
    /// text with other characters than [`id`](Self::id) may have, `.` and
    /// `..` among them. Nothing where there is an id, where the server gave
    /// none or an empty one, and where it is longer than
    /// [`MOST_ID_BYTES`].
    ///
    /// The status is posted, and a caller that keeps what a server answered
    /// keeps this. It is a stranger's text of any characters, so no path is
    /// ever written from it: no edit, deletion or note is made by it, as
    /// [`kept`](Self::kept) refuses it too. A status already written may
    /// [reply to it](crate::WrittenStatus::replying_to), as a request's JSON
    /// escapes it, and [`kept_unusual`](Self::kept_unusual) makes the status
    /// of it again. A caller that writes it into an address or shows it to
    /// anybody escapes it first.
    #[must_use]
    pub fn unusual_id(&self) -> Option<&str> {
        self.unusual.as_deref()
    }

    /// Where the message can be read: a Matrix message's `matrix.to` link,
    /// a Mastodon status's own page.
    #[must_use]
    pub fn permalink(&self) -> Option<&str> {
        self.permalink.as_deref()
    }

    /// The thread the message is in, where it is not the channel the
    /// message was posted to: the thread a Discord forum post opened, whose
    /// id is its first message's, and the thread a Discord message was
    /// posted into, by a bot or through a webhook. A later message, an
    /// edit, a deletion and a note go to that thread.
    #[must_use]
    pub fn thread(&self) -> Option<&str> {
        self.thread.as_deref()
    }

    /// The channel the message is in, by its id, as Slack's Web API answers
    /// a post with it: a target may name its channel by name, or a person
    /// by theirs, and a caller that keeps where a post went keeps this.
    /// Nothing from any other vendor, for a message kept or found, or where
    /// the answer names no channel by an id.
    #[must_use]
    pub fn channel(&self) -> Option<&str> {
        self.channel.as_deref()
    }
}

impl Target {
    /// What `response`, the answer to a request this target wrote, says:
    /// the message posted, with the vendor's id for it where it gave one,
    /// or why not.
    ///
    /// A success is any `2xx`, but where Slack's Web API answers `"ok":
    /// false`, as it answers every refusal, and an Apprise API `204`, as an
    /// older one says it keeps no configuration under the key. The message was taken whatever
    /// its id is, so an id that is not written as the vendor writes one is
    /// not kept, and a later message that replies to it cannot be written. A
    /// Mastodon server's is told apart, by [`Posted::unusual_id`].
    ///
    /// Slack repeats the message in its answer, so an answer may be longer
    /// than is read, [`MOST_ANSWER_BYTES`] or what the client that sent the
    /// request reads. Slack answers a refusal in a few words, and only a
    /// message it took at length, so a `2xx` too long to read is a message
    /// posted, with no id: said to be refused, it would be posted again by
    /// a caller that sends again what did not land.
    ///
    /// # Errors
    ///
    /// For a refusal, with the status, the vendor's own code for it where
    /// it names one, the wait it asks for, and an excerpt of what it said,
    /// withheld:
    ///
    /// - [`Kind::RateLimited`] for `429`, a `403` that asks for a wait or says
    ///   no request is left, Slack's `ratelimited` and Matrix's
    ///   `M_LIMIT_EXCEEDED`, with the wait Discord's `retry_after` and Matrix's
    ///   `retry_after_ms` name, else the `Retry-After`, else the rate-limit
    ///   fields' reset, as Mastodon names it.
    /// - [`Kind::AuthFailed`] for `401` and any other `403`, Slack's errors of
    ///   a token, Discord's `50001` and `50013`, and Matrix's `M_FORBIDDEN`,
    ///   `M_MISSING_TOKEN` and `M_UNKNOWN_TOKEN`.
    /// - [`Kind::Gone`] for a webhook's `404` and `410`, Slack's errors of a
    ///   webhook or a channel that is no more, Discord's `10003` and `10015`,
    ///   and the Bot Framework's `ConversationNotFound`,
    ///   `BotNotInConversationRoster` and `ConversationBlockedByUser`, and an
    ///   Apprise API's `404` and `204`.
    /// - [`Kind::TooLarge`] for `413`, Slack's `msg_too_long`, Discord's
    ///   `40005`, Matrix's `M_TOO_LARGE` and an Apprise API's `431`.
    /// - [`Kind::Down`] for `408` and `5xx` but `501`, Slack's errors of its
    ///   own failure and a Teams bot's `412`, which Microsoft says to send
    ///   again, with the wait its `Retry-After` asks for.
    /// - [`Kind::Refused`] for any other, a `501` and a redirect among them,
    ///   which is never followed with a credential. An Apprise API's `424`
    ///   is one: at least one service was not notified, and the others were,
    ///   so the same notice sent again is told to those twice.
    pub fn read(&self, response: &Response) -> Result<Posted, Error> {
        let vendor = self.vendor;
        let whole = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES);
        let document = whole.and_then(object);
        let slack_api = vendor == Vendor::Slack && !self.is_webhook();
        // An answer too long to read is no refusal, which is a few words.
        let refused_ok = slack_api
            && response.succeeded()
            && whole.is_some()
            && !document
                .as_ref()
                .and_then(|read| member(read, "ok"))
                .is_some_and(|ok| matches!(ok.value(), Value::Bool(true)));
        let unkept = vendor == Vendor::Apprise && response.status == NO_CONTENT;
        if response.succeeded() && !refused_ok && !unkept {
            let (given, thread) = match document.as_ref() {
                Some(read) if vendor == Vendor::Discord => discord_posted(self, read),
                Some(read) => (given_id(read, vendor), None),
                None => (None, None),
            };
            let id = given
                .filter(|id| shaped(vendor, id))
                .filter(|_| !self.is_webhook() || vendor == Vendor::Discord)
                .map(ToOwned::to_owned);
            let channel = document
                .as_ref()
                .filter(|_| slack_api)
                .and_then(|read| text(read, "channel"))
                .filter(|channel| slack_id(channel, &['C', 'D', 'G']));
            let unusual = document
                .as_ref()
                .filter(|_| vendor == Vendor::Mastodon && id.is_none())
                .and_then(unusual_id);
            return Ok(Posted {
                vendor,
                unusual: unusual.map(ToOwned::to_owned),
                channel: channel.map(ToOwned::to_owned),
                permalink: self.answered_link(document.as_ref(), id.as_deref()),
                id,
                thread: thread
                    .filter(|thread| snowflake(thread))
                    .map(ToOwned::to_owned),
            });
        }
        let code = coded(self, document.as_ref(), response);
        let kind = classified(self, response, code.as_deref());
        let said = response
            .json_body(MediaReading::Strict)
            .err()
            .and_then(|refused| refused.said().cloned());
        let retry_after = matches!(kind, Kind::RateLimited | Kind::Down)
            .then(|| waited(vendor, document.as_ref(), response))
            .flatten();
        Err(Error::of(kind, vendor)
            .answered(response.status, code.as_deref(), retry_after, said)
            .worded(
                worded(vendor, document.as_ref()),
                needed(self, document.as_ref()),
            ))
    }

    /// Where the message `id` can be read: a Matrix message's `matrix.to`
    /// link, of its room and its event, or the page a Mastodon status
    /// names, where it is a web address.
    fn answered_link(&self, read: Option<&Document<'_>>, id: Option<&str>) -> Option<String> {
        match (&self.way, self.vendor) {
            (Way::Api { place, .. }, Vendor::Matrix) => id.map(|id| matrix_to(place, id)),
            (_, Vendor::Mastodon) => read
                .and_then(|read| text(read, "url"))
                .filter(|url| web(url))
                .map(ToOwned::to_owned),
            _ => None,
        }
    }
}

/// The `matrix.to` link of the event `id` in the room `room`.
pub(crate) fn matrix_to(room: &str, id: &str) -> String {
    format!("{MATRIX_TO}#/{}/{}", escaped(room), escaped(id))
}

/// The member of a success that names the message: Slack's `ts`, Matrix's
/// `event_id`, the others' `id`.
const fn id_member(vendor: Vendor) -> &'static str {
    match vendor {
        Vendor::Slack => "ts",
        Vendor::Matrix => "event_id",
        Vendor::Discord
        | Vendor::Teams
        | Vendor::Mastodon
        | Vendor::Ntfy
        | Vendor::Gotify
        | Vendor::Apprise
        | Vendor::Webhook => "id",
    }
}

/// The id a success `read` names the message by, as text: Gotify's is a
/// number, written in decimal as the answer writes it, and every other
/// vendor's a string.
fn given_id<'d>(read: &'d Document<'_>, vendor: Vendor) -> Option<&'d str> {
    let named = member(read, id_member(vendor))?;
    match (vendor, named.value()) {
        (Vendor::Gotify, Value::Number(number)) => Some(number),
        (Vendor::Gotify, _) => None,
        _ => named.as_str(),
    }
}

/// The id a success `read` names the message by where that is no id its
/// vendor writes: a number as it is written, or a text, of at least one
/// byte and at most [`MOST_ID_BYTES`].
fn unusual_id<'d>(read: &'d Document<'_>) -> Option<&'d str> {
    let named = member(read, "id")?;
    let id = match named.value() {
        Value::Number(number) => number,
        _ => named.as_str()?,
    };
    bounded(id).then_some(id)
}

/// Whether `id` is as long as an id kept may be, whatever it says.
fn bounded(id: &str) -> bool {
    (1..=MOST_ID_BYTES).contains(&id.len())
}

/// The id of the message a Discord answer `read` names, and the thread it
/// is in, where it is in one.
///
/// A bot's first message of a forum post opens a thread, and Discord
/// answers with the thread, a channel, whose `message` is the message
/// posted
/// (<https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel>):
/// the thread is that channel. Any other answer is the message, whose
/// `channel_id` is the channel it is in
/// (<https://discord.com/developers/docs/resources/message#message-object>),
/// a thread where it is not the bot's channel. A webhook is not told its
/// channel, so the channel a webhook's message is in is a thread where the
/// webhook posts into a forum or names a thread as `thread_id`, or where
/// the message opened it: a forum post's thread has its first message's id
/// (<https://discord.com/developers/docs/topics/threads#forums>).
fn discord_posted<'d>(
    target: &Target,
    read: &'d Document<'_>,
) -> (Option<&'d str>, Option<&'d str>) {
    let id = text(read, "id");
    if let Way::Api { place, .. } = &target.way {
        if let Some(Value::Object(message)) = member(read, "message").map(|node| node.value()) {
            return (message.get("id").and_then(|posted| posted.as_str()), id);
        }
        let channel = text(read, "channel_id").filter(|channel| *channel != place.as_str());
        return (id, channel);
    }
    let channel = text(read, "channel_id");
    let named =
        matches!(&target.way, Way::Webhook { url: Some(url) } if names_thread(url.expose()));
    let threaded = target.forum || channel == id || named;
    (id, channel.filter(|_| threaded))
}

/// Whether the Discord webhook URL `url` names the thread it posts into as
/// `thread_id`
/// (<https://discord.com/developers/docs/resources/webhook#execute-webhook>).
pub(crate) fn names_thread(url: &str) -> bool {
    url.split_once('?')
        .is_some_and(|(_, query)| query.split('&').any(|pair| pair.starts_with("thread_id=")))
}

/// Whether `id` is written as `vendor` writes a message's id, at most
/// [`MOST_ID_BYTES`]: Slack's timestamp, digits, a `.` and digits; a
/// Discord snowflake; a Matrix event id, `$` and printable ASCII with no
/// quote or backslash, which JSON writes as they are; a Mastodon id, of
/// ASCII letters, digits, `-` and `_`, which covers Mastodon's numbers and
/// the ids of the servers that speak its API; an ntfy id, of ASCII letters
/// and digits; a Gotify id, a number in decimal; a Teams bot's activity
/// id, printable ASCII with no quote or backslash. None is `.` or `..`: an
/// id is written as a segment of a path, where either is a step, as
/// `lunarlight_http::is_segment_value` tells.
pub(crate) fn shaped(vendor: Vendor, id: &str) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    is_segment_value(id)
        && id.len() <= MOST_ID_BYTES
        && match vendor {
            Vendor::Slack => id
                .split_once('.')
                .is_some_and(|(seconds, sequence)| digits(seconds) && digits(sequence)),
            Vendor::Discord => snowflake(id),
            Vendor::Matrix => id.strip_prefix('$').is_some_and(|rest| {
                !rest.is_empty()
                    && rest
                        .bytes()
                        .all(|byte| byte.is_ascii_graphic() && byte != b'"' && byte != b'\\')
            }),
            Vendor::Mastodon => {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
            }
            Vendor::Ntfy => !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()),
            Vendor::Gotify => digits(id),
            // Neither names a message.
            Vendor::Apprise | Vendor::Webhook => false,
            // A Teams bot's activity id; a Teams webhook gives none.
            Vendor::Teams => {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_graphic() && byte != b'"' && byte != b'\\')
            }
        }
}

/// `body`, read as one JSON object in which no member is named twice, where
/// it is one: a member named twice is read as the first by some readers and
/// the last by others, so such an answer names nothing.
pub(crate) fn object(body: &[u8]) -> Option<Document<'_>> {
    let limits = Limits::default().bytes(MOST_ANSWER_BYTES).depth(MOST_DEPTH);
    parse_object(body, &Options::new().limits(limits)).ok()
}

/// The member `name` of the top object of `read`.
pub(crate) fn member<'d>(read: &'d Document<'_>, name: &str) -> Option<Node<'d>> {
    read.find(&[Step::Key(name)])
}

/// The member `name` of the object `node`, where it is a whole number,
/// below nothing or not.
pub(crate) fn signed(node: &Node<'_>, name: &str) -> Option<i64> {
    match node.get(Step::Key(name))?.value() {
        Value::Number(number) => number.parse().ok(),
        _ => None,
    }
}

/// The text of the member `name` of the top object of `read`.
fn text<'d>(read: &'d Document<'_>, name: &str) -> Option<&'d str> {
    member(read, name)?.as_str()
}

/// The vendor's own code for the refusal `read` answers, where it names
/// one that is kept: ASCII letters, digits and `_`, at most [`MOST_CODE`]
/// bytes.
///
/// Slack's is the word its webhook answers with, as text, or its Web
/// API's `error`; Discord's and ntfy's their numeric `code`; Teams' its
/// error's `code`; Matrix's its `errcode`. Mastodon names none, its
/// refusal being a sentence, and Gotify none but its status, as a number
/// and as the words HTTP names it by.
fn coded(target: &Target, read: Option<&Document<'_>>, response: &Response) -> Option<String> {
    let named = match target.vendor {
        Vendor::Slack if target.is_webhook() => response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_CODE.saturating_add(2))
            .and_then(|body| std::str::from_utf8(body).ok())
            .map(|said| said.trim().to_owned()),
        Vendor::Slack => text(read?, "error").map(str::to_owned),
        Vendor::Discord | Vendor::Ntfy => match member(read?, "code")?.value() {
            Value::Number(number) => Some(number.to_owned()),
            _ => None,
        },
        Vendor::Teams => read?
            .find(&[Step::Key("error"), Step::Key("code")])?
            .as_str()
            .map(str::to_owned),
        Vendor::Matrix => text(read?, "errcode").map(str::to_owned),
        Vendor::Mastodon | Vendor::Gotify | Vendor::Apprise | Vendor::Webhook => None,
    }?;
    let word = !named.is_empty()
        && named.len() <= MOST_CODE
        && named
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    word.then_some(named)
}

/// The vendor's own sentence for why it refused, which `read` says, where
/// it says one that is not blank: Discord's `message`
/// (<https://discord.com/developers/docs/reference#error-messages>), the
/// `error` of Matrix
/// (<https://spec.matrix.org/latest/client-server-api/#standard-error-response>),
/// Mastodon (<https://docs.joinmastodon.org/entities/Error/>), ntfy
/// (<https://docs.ntfy.sh/publish/#limitations>) and Apprise, the Bot Framework's
/// `error.message`
/// (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-api-reference?view=azure-bot-service-4.0#errorresponse-object>)
/// and Gotify's `errorDescription` (<https://gotify.net/api-docs>). Slack
/// names a refusal by its code alone, and what a plain webhook answers with
/// is not known.
///
/// A vendor's sentence may repeat what it was sent, so at most
/// [`MOST_SAID`] characters of it are kept, every credential withheld.
fn worded(vendor: Vendor, read: Option<&Document<'_>>) -> Option<Quoted> {
    let read = read?;
    let said = match vendor {
        Vendor::Discord => text(read, "message"),
        Vendor::Matrix | Vendor::Mastodon | Vendor::Ntfy | Vendor::Apprise => text(read, "error"),
        Vendor::Teams => read
            .find(&[Step::Key("error"), Step::Key("message")])?
            .as_str(),
        Vendor::Gotify => text(read, "errorDescription"),
        Vendor::Slack | Vendor::Webhook => None,
    }?
    .trim();
    (!said.is_empty()).then(|| Quoted::excerpt(said, MOST_SAID))
}

/// The scopes Slack's Web API says the token lacks: the `needed` its
/// answers carry beside the error `missing_scope`
/// (<https://docs.slack.dev/reference/methods/chat.postMessage/>), which
/// its pages name and do not describe, kept where they are written as
/// scopes are: lower-case ASCII letters, digits, `:`, `.`, `_`, `,` and
/// `-`, at most [`MOST_NEEDED_BYTES`].
fn needed(target: &Target, read: Option<&Document<'_>>) -> Option<String> {
    if target.vendor != Vendor::Slack || target.is_webhook() {
        return None;
    }
    let needed = text(read?, "needed")?;
    let written = !needed.is_empty()
        && needed.len() <= MOST_NEEDED_BYTES
        && needed.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b":._,-".contains(&byte)
        });
    written.then(|| needed.to_owned())
}

/// The kind of refusal `response` and the vendor's `code` name, for
/// `target`: the code where the vendor names one, and else the status and
/// headers, read as [`Refusal`] reads them for every client of a service.
fn classified(target: &Target, response: &Response, code: Option<&str>) -> Kind {
    let vendor = target.vendor;
    let named = code.and_then(|code| match vendor {
        Vendor::Slack => Refusal::of(code).map(slack_kind),
        Vendor::Discord if DISCORD_GONE.contains(&code) => Some(Kind::Gone),
        Vendor::Discord if DISCORD_AUTH.contains(&code) => Some(Kind::AuthFailed),
        Vendor::Discord if code == DISCORD_LARGE => Some(Kind::TooLarge),
        Vendor::Matrix if code == "M_LIMIT_EXCEEDED" => Some(Kind::RateLimited),
        Vendor::Matrix if MATRIX_AUTH.contains(&code) => Some(Kind::AuthFailed),
        Vendor::Matrix if code == "M_TOO_LARGE" => Some(Kind::TooLarge),
        Vendor::Teams if TEAMS_GONE.contains(&code) => Some(Kind::Gone),
        _ => None,
    });
    if target.is_teams_bot() && response.status == PRECONDITION_FAILED {
        return Kind::Down;
    }
    if vendor == Vendor::Apprise {
        match response.status {
            NO_CONTENT | NOT_FOUND => return Kind::Gone,
            FIELDS_TOO_LARGE => return Kind::TooLarge,
            _ => {}
        }
    }
    named.unwrap_or(match response.refusal() {
        Some(ServiceRefusal::Unauthorized) => Kind::AuthFailed,
        // Only a webhook's URL is gone where it is not found: an API's
        // channel or message is the request's to change.
        Some(ServiceRefusal::Gone) if target.is_webhook() => Kind::Gone,
        Some(ServiceRefusal::TooLarge) => Kind::TooLarge,
        Some(ServiceRefusal::RateLimited) => Kind::RateLimited,
        Some(ServiceRefusal::Overloaded | ServiceRefusal::ServerError) => Kind::Down,
        _ => Kind::Refused,
    })
}

/// The kind of refusal Slack's `refusal` is.
const fn slack_kind(refusal: Refusal) -> Kind {
    match refusal {
        Refusal::Token => Kind::AuthFailed,
        Refusal::RateLimited => Kind::RateLimited,
        Refusal::Gone => Kind::Gone,
        Refusal::TooLarge => Kind::TooLarge,
        Refusal::Down => Kind::Down,
    }
}

/// The wait an answer asks for: Discord's `retry_after`, in seconds, and
/// Matrix's `retry_after_ms`, each where its body names one, else its
/// `Retry-After`, else when its rate limit resets, as Mastodon's
/// `X-RateLimit-Reset` names it.
///
/// A body's number is read as `lunarlight-json` reads a span of time: in
/// decimal as it is written, a fraction and an exponent included, so that
/// `2500.5` milliseconds is 2.5005 seconds here as wherever a body's wait
/// is read.
fn waited(vendor: Vendor, read: Option<&Document<'_>>, response: &Response) -> Option<Duration> {
    // A body that is not read, or names no number of no less than nothing,
    // leaves the wait to the headers.
    let number = |name: &str, unit: Unit| member(read?, name)?.duration(unit);
    let named = match vendor {
        Vendor::Discord => number("retry_after", Unit::Second),
        Vendor::Matrix => number("retry_after_ms", Unit::Millisecond),
        Vendor::Slack
        | Vendor::Teams
        | Vendor::Mastodon
        | Vendor::Ntfy
        | Vendor::Gotify
        | Vendor::Apprise
        | Vendor::Webhook => None,
    };
    named
        .or_else(|| response.retry_after())
        .or_else(|| response.rate_limit_reset())
}

#[cfg(test)]
mod tests;
