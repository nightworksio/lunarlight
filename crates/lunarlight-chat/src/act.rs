//! What is done to a message already posted: what it says edited, the
//! message deleted, pinned or unpinned, and on Discord crossposted or a
//! thread opened under it, renamed, archived or locked.
//!
//! Each is one request, written from the message as the vendor answered it
//! when it was posted, and the answer is read as a post's is. What the
//! vendor answers where the message already is as asked, a message deleted
//! that is gone or one pinned that was, is read as done: a request sent
//! again after its answer was lost then finds its work done.

use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::status::GONE;
use lunarlight_http::{
    IdempotencyKey, Method, Request, Response, encode_segment, is_segment_value,
};
use lunarlight_json::{Document, New};
use lunarlight_secret::{Secret, SecretText};

use crate::answer::{MOST_ANSWER_BYTES, Posted, member, names_thread, object};
use crate::error::{Error, Kind};
use crate::forum::{DISCORD_CROSSPOSTED, DISCORD_OPENED};
use crate::history::items;
use crate::request::{JSON, MATRIX_MESSAGE, activities_url, room_url};
use crate::target::{Target, Way};
use crate::thread::{Thread, narrow};
use crate::vendor::Vendor;
use crate::write;

/// The tag a Matrix edit's transaction id is drawn under, from the post's
/// key, the message's place, the event it edits and what the edit says.
const EDIT_TXN: &str = "lunarlight-chat/edit/1";
/// The tag a Matrix redaction's transaction id is drawn under, from the
/// event it redacts.
const REDACT_TXN: &str = "lunarlight-chat/redact/1";
/// The state event that holds a Matrix room's pinned events
/// (<https://spec.matrix.org/latest/client-server-api/#mroompinned_events>).
pub(crate) const PINNED_EVENTS: &str = "m.room.pinned_events";
/// Slack's error of a message that is not there, to delete or to unpin
/// (<https://docs.slack.dev/reference/methods/chat.delete/>;
/// <https://docs.slack.dev/reference/methods/pins.remove/>).
const SLACK_GONE: &str = "message_not_found";
/// Slack's error of a message to pin that is pinned
/// (<https://docs.slack.dev/reference/methods/pins.add/>).
const SLACK_PINNED: &str = "already_pinned";
/// Slack's error of a message to unpin that is not pinned
/// (<https://docs.slack.dev/reference/methods/pins.remove/>).
const SLACK_UNPINNED: &str = "no_pin";
/// Discord's code of a message that is not there, `10008`, `Unknown
/// Message`
/// (<https://discord.com/developers/docs/topics/opcodes-and-status-codes#json-json-error-codes>).
const DISCORD_NO_MESSAGE: &str = "10008";
/// Discord's code of a channel that is not there, a thread among them,
/// `10003`, `Unknown Channel` (same page).
const DISCORD_NO_CHANNEL: &str = "10003";
/// The Bot Framework's code of a conversation that does not exist or is
/// deleted
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/build-conversational-capability#status-codes-from-bot-conversational-apis>).
const TEAMS_NO_CONVERSATION: &str = "ConversationNotFound";
/// Matrix's code of what is not there
/// (<https://spec.matrix.org/latest/client-server-api/#common-error-codes>).
const MATRIX_NOT_FOUND: &str = "M_NOT_FOUND";
/// Matrix's code of an error it has no other for, whose HTTP status says
/// what it is
/// (<https://spec.matrix.org/latest/client-server-api/#standard-error-response>).
const MATRIX_UNKNOWN: &str = "M_UNKNOWN";
/// The status of a message that is not there.
const NOT_FOUND: u16 = 404;
/// What a Discord webhook's edit asks with so that Discord takes the
/// message's `components`
/// (<https://discord.com/developers/docs/resources/webhook#edit-webhook-message>).
const WITH_COMPONENTS: &str = "with_components=true";

/// What is done to a message already posted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Act {
    /// What it says is replaced.
    Edit,
    /// It is deleted, or redacted on Matrix.
    Delete,
    /// It is pinned to its channel or to the account.
    Pin,
    /// It is unpinned.
    Unpin,
    /// A Discord announcement is crossposted to the channels that follow
    /// its channel.
    Crosspost,
    /// A Discord thread is opened under it.
    OpenThread,
    /// The Discord thread it is in or opened is renamed.
    Rename,
    /// The Discord thread it is in or opened is archived.
    Archive,
    /// The Discord thread it is in or opened is locked.
    Lock,
}

impl Act {
    /// Every act, in the order they are declared.
    pub const ALL: [Self; 9] = [
        Self::Edit,
        Self::Delete,
        Self::Pin,
        Self::Unpin,
        Self::Crosspost,
        Self::OpenThread,
        Self::Rename,
        Self::Archive,
        Self::Lock,
    ];

    /// The act's name, in `snake_case`: the word a vector names it by, the
    /// same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Delete => "delete",
            Self::Pin => "pin",
            Self::Unpin => "unpin",
            Self::Crosspost => "crosspost",
            Self::OpenThread => "open_thread",
            Self::Rename => "rename",
            Self::Archive => "archive",
            Self::Lock => "lock",
        }
    }
}

/// The pinned events of a Matrix room, in the order the room holds them.
///
/// A room keeps its pins as one list, which is read, changed and written
/// whole, so a pin of another's is kept as the room holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pins {
    events: Vec<String>,
}

impl Pins {
    /// The ids of the pinned events, in order.
    #[must_use]
    pub fn events(&self) -> &[String] {
        &self.events
    }

    /// Whether `message` is pinned.
    #[must_use]
    pub fn holds(&self, message: &Posted) -> bool {
        matrix_id(message).is_some_and(|id| self.events.iter().any(|event| event == id))
    }

    /// The same pins and `message` after them, where it is a Matrix
    /// message with an id that is not pinned yet.
    #[must_use]
    pub fn with(mut self, message: &Posted) -> Self {
        if let Some(id) = matrix_id(message).filter(|_| !self.holds(message)) {
            self.events.push(id.to_owned());
        }
        self
    }

    /// The same pins without `message`.
    #[must_use]
    pub fn without(mut self, message: &Posted) -> Self {
        if let Some(id) = matrix_id(message) {
            self.events.retain(|event| event != id);
        }
        self
    }
}

/// Whether `error` is Matrix's answer for what is not there: an event to
/// redact that is gone, a room's state that was never set.
pub(crate) fn matrix_absent(error: &Error) -> bool {
    error.status() == Some(NOT_FOUND) && error.code() == Some(MATRIX_NOT_FOUND)
}

/// The event ids `read`, the content of a room's pinned events, lists, in
/// its order: none where it names no list, and nothing where its `pinned`
/// is no list or lists what is no text, as such a content is not read
/// whole.
fn listed(read: &Document<'_>) -> Option<Vec<String>> {
    let Some(pinned) = member(read, "pinned") else {
        return Some(Vec::new());
    };
    items(&pinned)?
        .map(|event| event.as_str().map(ToOwned::to_owned))
        .collect()
}

/// The id of `message`, where it is a Matrix message that has one.
fn matrix_id(message: &Posted) -> Option<&str> {
    message.id().filter(|_| message.vendor() == Vendor::Matrix)
}

impl Target {
    /// The request that makes `message`, posted as message `index` of a
    /// thread, say message `index` of `thread`, the post as it reads now,
    /// cut by this target.
    ///
    /// The message keeps where it is: in its thread, after the one before
    /// it. A post that is cut into more messages, or fewer, than it was
    /// is the caller's to post on or delete the rest of. Slack's Web API
    /// edits through `chat.update`, a Discord bot or webhook a message it
    /// posted, in the thread the message is in, a webhook asking Discord
    /// to take the first message's buttons, which it otherwise drops, a
    /// Teams bot an activity, Mastodon a status. A Matrix edit is
    /// an `m.replace` event, sent under a transaction id drawn from the
    /// post's key, the message's place, the event and what the edit says,
    /// so that each different edit is a transaction of its own, which a
    /// homeserver never answers with an earlier edit's event, and the same
    /// edit sent again is taken once.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `thread` was cut for another vendor, or
    /// the target edits nothing: a Slack or a Teams webhook, ntfy, Gotify, Apprise;
    /// [`Kind::NoPart`] where `thread` has no message `index`;
    /// [`Kind::BadId`] where `message` is another vendor's or has no id;
    /// [`Kind::NoKey`] for Matrix, where the post has no key;
    /// [`Kind::TooNarrow`] where a Matrix edit, which says its text twice,
    /// is longer than a message may be even with its fallback shortened:
    /// a message cut to the very bound leaves no room for the edit's own
    /// members, so a post that may be edited is cut with a few hundred
    /// bytes to spare.
    pub fn edit(&self, thread: &Thread, index: usize, message: &Posted) -> Result<Request, Error> {
        self.edited(thread, index, message, None)
    }

    /// The request [`edit`](Self::edit) writes, sent to a Matrix room under
    /// the transaction id `key`, which the caller keeps for this one edit,
    /// percent-encoded, as a Matrix message posted under a key of the
    /// caller's is: the post's own key is not needed, and the same edit
    /// sent again under `key` is taken once.
    ///
    /// # Errors
    ///
    /// As [`edit`](Self::edit), and [`Kind::Unsupported`] for a target that
    /// is not a Matrix room, the one vendor whose edit is taken once under
    /// a key.
    pub fn edit_keyed(
        &self,
        thread: &Thread,
        index: usize,
        message: &Posted,
        key: &IdempotencyKey,
    ) -> Result<Request, Error> {
        if !matches!((&self.way, self.vendor), (Way::Api { .. }, Vendor::Matrix)) {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        self.edited(thread, index, message, Some(key))
    }

    /// The request that edits `message`, sent under `keyed` where the
    /// caller gives one.
    fn edited(
        &self,
        thread: &Thread,
        index: usize,
        message: &Posted,
        keyed: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        if thread.vendor() != vendor {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let part = thread
            .parts
            .get(index)
            .ok_or_else(|| Error::of(Kind::NoPart, vendor))?;
        let id = self.aimed(message)?;
        let body = write::edit_body(self, &thread.head, part, index == 0, id);
        let request = match (&self.way, vendor) {
            (Way::Webhook { url: Some(url) }, Vendor::Discord) => {
                // A webhook's buttons are kept only where the edit asks
                // for them, as its post did.
                let buttons = index == 0 && !thread.head.buttons.is_empty();
                Request::new(
                    Method::Patch,
                    self.message_url(url, id, self.thread_of(message), buttons)?,
                )
            }
            (Way::Api { base, .. }, Vendor::Slack) => under(Method::Post, base, "chat.update"),
            (Way::Api { base, place, .. }, Vendor::Discord) => under(
                Method::Patch,
                base,
                &discord_message(self.thread_of(message).unwrap_or(place), id)?,
            ),
            (Way::Api { base, place, .. }, Vendor::Teams) => Request::new(
                Method::Put,
                SecretText::plain(format!(
                    "{}/{}",
                    activities_url(base, place)?,
                    segment(vendor, id)?
                )),
            ),
            (Way::Api { base, place, .. }, Vendor::Matrix) => {
                let most = self
                    .limits
                    .most_message()
                    .or_else(|| self.most_message())
                    .unwrap_or(usize::MAX);
                if body.len() > most {
                    return Err(narrow(vendor, body.len(), most));
                }
                let txn = if let Some(key) = keyed {
                    segment(vendor, key.as_str())?
                } else {
                    let key = thread
                        .key
                        .as_ref()
                        .ok_or_else(|| Error::of(Kind::NoKey, vendor))?;
                    let place_of = u64::try_from(index).unwrap_or(u64::MAX);
                    Parts::new(Framing::BigEndian, EDIT_TXN)
                        .part(key.as_str())
                        .part(place_of.to_be_bytes())
                        .part(id)
                        .part(body.as_bytes())
                        .digest()
                        .half_hex()
                };
                Request::new(
                    Method::Put,
                    SecretText::plain(format!(
                        "{}/send/{MATRIX_MESSAGE}/{txn}",
                        room_url(base, place)?
                    )),
                )
                .repeatable()
            }
            (Way::Server { base, .. }, Vendor::Mastodon) => under(
                Method::Put,
                base,
                &format!("api/v1/statuses/{}", segment(vendor, id)?),
            ),
            _ => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        Ok(self.sent(request, Some(body)))
    }

    /// The request that deletes `message`.
    ///
    /// Slack's Web API deletes through `chat.delete`, a Discord bot or
    /// webhook the message it posted, in the thread the message is in, a
    /// Teams bot its activity, Mastodon a status. A Matrix message is redacted, under a transaction id drawn
    /// from its event, so that a homeserver that keeps transactions per
    /// endpoint never answers it with the redaction of another event.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target deletes nothing: a Slack or a
    /// Teams webhook, ntfy, Gotify, Apprise, whose application may post and not
    /// delete; [`Kind::BadId`] as [`edit`](Self::edit).
    pub fn delete(&self, message: &Posted) -> Result<Request, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        let id = self.aimed(message)?;
        let (request, body) = match (&self.way, vendor) {
            (Way::Webhook { url: Some(url) }, Vendor::Discord) => (
                Request::new(
                    Method::Delete,
                    self.message_url(url, id, self.thread_of(message), false)?,
                ),
                None,
            ),
            (Way::Api { base, place, .. }, Vendor::Slack) => (
                under(Method::Post, base, "chat.delete"),
                Some(slack_message((place, self.team.as_deref()), "ts", id)),
            ),
            (Way::Api { base, place, .. }, Vendor::Discord) => (
                under(
                    Method::Delete,
                    base,
                    &discord_message(self.thread_of(message).unwrap_or(place), id)?,
                ),
                None,
            ),
            (Way::Api { base, place, .. }, Vendor::Teams) => (
                Request::new(
                    Method::Delete,
                    SecretText::plain(format!(
                        "{}/{}",
                        activities_url(base, place)?,
                        segment(vendor, id)?
                    )),
                ),
                None,
            ),
            (Way::Api { base, place, .. }, Vendor::Matrix) => {
                let txn = Parts::new(Framing::BigEndian, REDACT_TXN)
                    .part(id)
                    .digest()
                    .half_hex();
                let room = room_url(base, place)?;
                (redaction(&room, id, &txn)?, Some("{}".to_owned()))
            }
            (Way::Server { base, .. }, Vendor::Mastodon) => (
                under(
                    Method::Delete,
                    base,
                    &format!("api/v1/statuses/{}", segment(vendor, id)?),
                ),
                None,
            ),
            _ => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        Ok(self.sent(request, body))
    }

    /// The request [`delete`](Self::delete) writes, sent to a Matrix room
    /// under the transaction id `key`, which the caller keeps for this one
    /// redaction, percent-encoded, as an edit under a key of the caller's
    /// is: a caller that names each thing it does by a key of its own
    /// names its redactions so too, and the same one sent again under
    /// `key` is taken once.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Matrix room, the
    /// one vendor whose delete is taken once under a key; [`Kind::BadId`]
    /// as [`edit`](Self::edit).
    pub fn delete_keyed(&self, message: &Posted, key: &IdempotencyKey) -> Result<Request, Error> {
        let (Way::Api { base, place, .. }, Vendor::Matrix) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let id = self.aimed(message)?;
        let txn = segment(self.vendor, key.as_str())?;
        let request = redaction(&room_url(base, place)?, id, &txn)?;
        Ok(self.sent(request, Some("{}".to_owned())))
    }

    /// The request that pins `message`: to its channel on Slack's Web API
    /// (`pins.add`) and for a Discord bot, to the account's profile on
    /// Mastodon. A Discord forum's post is pinned to the top of its forum,
    /// by its thread's flags
    /// (<https://discord.com/developers/docs/resources/channel#modify-channel>).
    /// A Matrix room's pins are one list, read with [`pins`](Self::pins)
    /// and written with [`repin`](Self::repin).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target pins nothing this way: a
    /// webhook, a Teams bot, Matrix, ntfy, Gotify, Apprise; [`Kind::BadId`] as
    /// [`edit`](Self::edit).
    pub fn pin(&self, message: &Posted) -> Result<Request, Error> {
        self.pinned(message, Act::Pin)
    }

    /// The request that unpins `message`, as [`pin`](Self::pin) pins it
    /// (`pins.remove` on Slack).
    ///
    /// # Errors
    ///
    /// As [`pin`](Self::pin).
    pub fn unpin(&self, message: &Posted) -> Result<Request, Error> {
        self.pinned(message, Act::Unpin)
    }

    /// The request that pins `message`, or unpins it where `act` is
    /// [`Act::Unpin`].
    fn pinned(&self, message: &Posted, act: Act) -> Result<Request, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        if self.forum && matches!(self.way, Way::Api { .. }) {
            return self.forum_pinned(message, act);
        }
        let id = self.aimed(message)?;
        let pin = act == Act::Pin;
        let (request, body) = match (&self.way, vendor) {
            (Way::Api { base, place, .. }, Vendor::Slack) => (
                under(
                    Method::Post,
                    base,
                    if pin { "pins.add" } else { "pins.remove" },
                ),
                Some(slack_message(
                    (place, self.team.as_deref()),
                    "timestamp",
                    id,
                )),
            ),
            (Way::Api { base, place, .. }, Vendor::Discord) => (
                under(
                    if pin { Method::Put } else { Method::Delete },
                    base,
                    &format!("channels/{place}/messages/pins/{}", segment(vendor, id)?),
                ),
                None,
            ),
            (Way::Server { base, .. }, Vendor::Mastodon) => (
                under(
                    Method::Post,
                    base,
                    &format!(
                        "api/v1/statuses/{}/{}",
                        segment(vendor, id)?,
                        if pin { "pin" } else { "unpin" }
                    ),
                ),
                None,
            ),
            _ => return Err(Error::of(Kind::Unsupported, vendor)),
        };
        Ok(self.sent(request, body))
    }

    /// What `response`, the answer to the request of `act` this target
    /// wrote, says: done, or why not.
    ///
    /// A refusal is read as [`read`](Self::read) reads a post's, but where
    /// the message already is as asked, which is done: on Slack a message
    /// to delete or to unpin that is not found, one to pin that is pinned
    /// and one to unpin that is not; a Discord message to delete or unpin
    /// that is not there (`10008`), one to crosspost that is crossposted
    /// (`40033`) and one to open a thread under that has one (`160004`);
    /// a Teams activity, a Matrix event or a Mastodon status to delete
    /// that is not found; and on every vendor a message to delete that is
    /// answered `410`, which says it is gone for good.
    ///
    /// A message to delete is gone with what it was in, too: a Discord
    /// channel or thread that is not there (`10003`), and a Teams
    /// conversation (`ConversationNotFound`). A Discord webhook that is not
    /// there (`10015`) is a refusal, [`Kind::Gone`]: what it posted stays in
    /// the channel, and a bot that may manage messages deletes it.
    ///
    /// A `404` is also what a proxy answers, or a server at a base that is
    /// not the vendor's, and a post told as deleted that still stands is
    /// not looked for again. So Discord and Matrix are believed by their
    /// code alone, and a caller is told a refusal with the status `404`:
    ///
    /// - on Discord, of an answer that names no code, or `0`, its general
    ///   error, which says nothing of the message;
    /// - on Matrix, of one that names none, as a homeserver names one with
    ///   each error, or `M_UNRECOGNIZED`, which says the homeserver has no
    ///   such endpoint. `M_UNKNOWN` leaves the status to say what is wrong,
    ///   so with a `404` the event is not there.
    ///
    /// Mastodon names no code, and a Teams `404` may come with none, so
    /// either's is taken as the message not there, whoever answered it: a
    /// caller whose requests pass through a proxy of its own reads the
    /// message back where it has to be sure.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_act(&self, act: Act, response: &Response) -> Result<(), Error> {
        match self.read(response) {
            Ok(_) => Ok(()),
            Err(error) if self.already(act, &error) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Whether `error`, a refusal of `act`, says the message already is as
    /// asked.
    pub(crate) fn already(&self, act: Act, error: &Error) -> bool {
        let code = error.code().unwrap_or_default();
        let missing = error.status() == Some(NOT_FOUND);
        // What is gone for good is deleted, whichever vendor says so.
        if act == Act::Delete && error.status() == Some(GONE) {
            return true;
        }
        match (self.vendor, act) {
            (Vendor::Slack, Act::Delete) => code == SLACK_GONE,
            (Vendor::Slack, Act::Pin) => code == SLACK_PINNED,
            (Vendor::Slack, Act::Unpin) => code == SLACK_UNPINNED || code == SLACK_GONE,
            (Vendor::Discord, Act::Delete) => {
                code == DISCORD_NO_MESSAGE || code == DISCORD_NO_CHANNEL
            }
            (Vendor::Discord, Act::Unpin) => code == DISCORD_NO_MESSAGE,
            (Vendor::Discord, Act::Crosspost) => code == DISCORD_CROSSPOSTED,
            (Vendor::Discord, Act::OpenThread) => code == DISCORD_OPENED,
            (Vendor::Matrix, Act::Delete) => {
                matrix_absent(error) || missing && code == MATRIX_UNKNOWN
            }
            // The codes of a conversation the bot may not reach, one it was
            // taken out of, say nothing of the message.
            (Vendor::Teams, Act::Delete) => {
                missing && (code == TEAMS_NO_CONVERSATION || error.reason() != Kind::Gone)
            }
            (Vendor::Mastodon, Act::Delete) => missing,
            _ => false,
        }
    }

    /// The request that reads the pinned events of the Matrix room.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Matrix room.
    pub fn pins(&self) -> Result<Request, Error> {
        let url = self.pins_url()?;
        Ok(self.sent(Request::new(Method::Get, SecretText::plain(url)), None))
    }

    /// What `response`, the answer to the request [`pins`](Self::pins)
    /// wrote, holds: the room's pinned events, each id as the room holds
    /// it; none where the room has never pinned one, which Matrix answers
    /// as `404` and `M_NOT_FOUND`, or where its list names none.
    ///
    /// The list is written back whole, so one that is not read whole is
    /// no list of none: pins written over it would unpin what others
    /// pinned.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), a `404` under any other code among them;
    /// [`Kind::Refused`] with the status for a success that is not read
    /// whole: longer than [`MOST_ANSWER_BYTES`], which holds any event's
    /// content, not a JSON object, with a member named twice, or whose
    /// `pinned` is no list or lists what is no text;
    /// [`Kind::Unsupported`] for a target that is not a Matrix room.
    pub fn read_pins(&self, response: &Response) -> Result<Pins, Error> {
        self.pins_url()?;
        match self.read(response) {
            Ok(_) => {}
            Err(error) if matrix_absent(&error) => return Ok(Pins::default()),
            Err(error) => return Err(error),
        }
        response
            .body
            .as_deref()
            .and_then(object)
            .and_then(|read| listed(&read))
            .map(|events| Pins { events })
            .ok_or_else(|| {
                Error::of(Kind::Refused, self.vendor).answered(response.status, None, None, None)
            })
    }

    /// The request that sets the pinned events of the Matrix room to
    /// `pins`.
    ///
    /// # Errors
    ///
    /// As [`pins`](Self::pins).
    pub fn repin(&self, pins: &Pins) -> Result<Request, Error> {
        let url = self.pins_url()?;
        let events: Vec<&str> = pins.events.iter().map(String::as_str).collect();
        let body = New::Object(vec![("pinned", New::strings(&events))]).compact();
        Ok(self.sent(
            Request::new(Method::Put, SecretText::plain(url)).repeatable(),
            Some(body),
        ))
    }

    /// The URL of the Matrix room's pinned events.
    fn pins_url(&self) -> Result<String, Error> {
        match (&self.way, self.vendor) {
            (Way::Api { base, place, .. }, Vendor::Matrix) => {
                Ok(format!("{}/state/{PINNED_EVENTS}", room_url(base, place)?))
            }
            _ => Err(Error::of(Kind::Unsupported, self.vendor)),
        }
    }

    /// The id of `message`, where it is this target's vendor's and has one.
    pub(crate) fn aimed<'p>(&self, message: &'p Posted) -> Result<&'p str, Error> {
        message
            .id()
            .filter(|_| message.vendor() == self.vendor)
            .ok_or_else(|| Error::of(Kind::BadId, self.vendor))
    }

    /// `request` with the target's credential, carrying `body` as JSON
    /// where there is one, and its agent, its headers in the order a
    /// post's are, reading at most [`MOST_ANSWER_BYTES`] of its answer.
    pub(crate) fn sent(&self, request: Request, body: Option<String>) -> Request {
        let request = self.authorized(request);
        let request = match body {
            Some(body) => request
                .header("Content-Type", SecretText::plain(JSON))
                .body(body),
            None => request,
        };
        self.identify(request).at_most(MOST_ANSWER_BYTES)
    }

    /// The URL of the message `id` of the Discord webhook `url`: its path
    /// and `/messages/` and the id, then its query, which names the thread
    /// it posts in (<https://discord.com/developers/docs/resources/webhook#edit-webhook-message>),
    /// or else `thread`, the thread the message is in, where it is in one,
    /// and asks Discord to take the message's `components` where it
    /// carries `buttons`, which it otherwise passes over; held as
    /// [`hooked`](Self::hooked) holds a URL made from the webhook's.
    fn message_url(
        &self,
        url: &Secret<String>,
        id: &str,
        thread: Option<&str>,
        buttons: bool,
    ) -> Result<SecretText, Error> {
        let id = segment(self.vendor, id)?;
        let whole = url.expose();
        let (path, query) = whole
            .split_once('?')
            .map_or((whole.as_str(), None), |(path, query)| (path, Some(query)));
        let path = path.trim_end_matches('/');
        let named = thread
            .filter(|_| !names_thread(whole))
            .map(|thread| format!("thread_id={}", escaped(thread)));
        let shown = buttons.then_some(WITH_COMPONENTS);
        let query: Vec<&str> = query
            .into_iter()
            .chain(named.as_deref())
            .chain(shown)
            .collect();
        let built = if query.is_empty() {
            format!("{path}/messages/{id}")
        } else {
            format!("{path}/messages/{id}?{}", query.join("&"))
        };
        Ok(self.hooked(url, &built))
    }
}

/// The request that redacts the event `id` of the Matrix room at the URL
/// `room`, under the transaction id `txn`, written as a segment of a path
/// (<https://spec.matrix.org/latest/client-server-api/#put_matrixclientv3roomsroomidredacteventidtxnid>).
///
/// # Errors
///
/// [`Kind::BadId`] as [`segment`].
fn redaction(room: &str, id: &str, txn: &str) -> Result<Request, Error> {
    let id = segment(Vendor::Matrix, id)?;
    let url = SecretText::plain(format!("{room}/redact/{id}/{txn}"));
    Ok(Request::new(Method::Put, url).repeatable())
}

/// The path of the Discord message `id` in the channel or thread
/// `channel`.
///
/// # Errors
///
/// [`Kind::BadId`] as [`segment`].
fn discord_message(channel: &str, id: &str) -> Result<String, Error> {
    let channel = segment(Vendor::Discord, channel)?;
    let id = segment(Vendor::Discord, id)?;
    Ok(format!("channels/{channel}/messages/{id}"))
}

/// A request of `method` to `path` under the API at `base`.
pub(crate) fn under(method: Method, base: &str, path: &str) -> Request {
    Request::new(method, SecretText::plain(format!("{base}/{path}")))
}

/// A Slack message named by its channel, the workspace it is in where the
/// target names one, and its timestamp, the member `name` holds.
fn slack_message((channel, team): (&str, Option<&str>), name: &str, ts: &str) -> String {
    let mut members = vec![("channel", New::String(channel))];
    if let Some(team) = team {
        members.push(("team_id", New::String(team)));
    }
    members.push((name, New::String(ts)));
    New::Object(members).compact()
}

/// `id`, a name `vendor` gave or a key of the caller's, as one segment of a
/// path. Every id is checked where it is taken, and here once more, as this
/// is where one that names nothing would lead to another path.
///
/// # Errors
///
/// [`Kind::BadId`] where it is empty, `.` or `..`, which a URL's path reads
/// as a step however they are escaped.
pub(crate) fn segment(vendor: Vendor, id: &str) -> Result<String, Error> {
    if is_segment_value(id) {
        Ok(encode_segment(id))
    } else {
        Err(Error::of(Kind::BadId, vendor))
    }
}

/// `text` as a value of a query, of a header or of a link's fragment, none
/// of which reads a dot as a step.
pub(crate) fn escaped(text: &str) -> String {
    encode_segment(text)
}

#[cfg(test)]
mod tests;
