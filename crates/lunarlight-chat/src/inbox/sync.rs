//! A Matrix room read through the bot's own sync, where no homeserver
//! pushes to an application service: the commands given in it since the
//! last sync, read as a transaction's are
//! (<https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3sync>).
//!
//! A sync names where the next one begins, and the caller keeps that
//! [`Cursor`] between syncs. The first sync, which names none, answers at
//! once with the room's latest messages: each was given before anything
//! listened, and is either answered already or was never asked of this
//! listener, so none of them is read as a command.

use std::time::Duration;

use lunarlight_http::Request;
use lunarlight_json::{New, Node, Toward};

use super::matrix::{MOST_EVENT_BYTES, itemised, said};
use super::{Inbox, Interaction, Taking};
use crate::act::escaped;
use crate::error::{Error, Kind};
use crate::history::{Cursor, at, optional_list_at, text_at};
use crate::request::MATRIX_MESSAGE;
use crate::target::{Target, Way, room_id};
use crate::vendor::Vendor;

/// The most bytes of a message as a sync gives it: its event, and up to
/// three more that a homeserver writes beside it, its newest edit, and the
/// latest event of the thread it opened with that one's newest edit
/// (<https://spec.matrix.org/latest/client-server-api/#aggregations-of-child-events>).
pub(super) const MOST_MESSAGE_BYTES: usize = 4 * MOST_EVENT_BYTES;
/// The bytes of a sync's answer kept for what the filter cannot leave out
/// of it, which is passed over unread: what was sent to the bot's device,
/// which any user of any server may, a hundred messages of 64 KiB at a time
/// from Synapse (`MAX_TO_DEVICE_CONTENT_SIZE` and the limit of
/// `get_messages_for_device`), some 6.25 MiB, and invitations. Held to less,
/// a stranger's messages would make each sync too long to read, and the same
/// ones come again until one is read.
pub(super) const MOST_BESIDE_BYTES: usize = 11 * 1024 * 1024;
/// The most bytes of a sync's answer that is read, 16 MiB: the room's latest
/// [`SYNC_MESSAGES`] messages, each as long as Matrix lets an event be, with
/// its edit and its thread's latest beside it, which are 5 MiB, and 11 MiB
/// for what the filter cannot leave out. An answer to a sync that asks for
/// more messages is read to 256 KiB more for each.
pub const MOST_SYNC_BYTES: usize = MOST_BESIDE_BYTES + SYNC_MESSAGES * MOST_MESSAGE_BYTES;
/// How many of a room's messages one sync asks for at most, where the
/// caller asks for no other number: more given between two syncs than this
/// are passed over, as the timeline says it is limited.
pub const SYNC_MESSAGES: usize = 20;
/// The most of a room's messages a caller may have one sync ask for: a
/// homeserver holds a filter to a most of its own, and Synapse's is this
/// one unless its administrator sets another
/// (<https://element-hq.github.io/synapse/latest/usage/configuration/config_documentation.html#filter_timeline_limit>).
pub const MOST_SYNC_MESSAGES: usize = 100;
/// The longest a sync waits for a message, in milliseconds, unless its
/// caller says otherwise by [`Syncing::wait_as_asked`]: within the
/// minute a proxy commonly holds an idle connection open, so that a wait
/// that finds nothing is answered, and not cut.
pub const MOST_SYNC_WAIT_MS: u64 = 30_000;

/// How a sync is asked: since when, how long it waits for a message, and
/// how many of each room's messages it asks for. One value asks the sync
/// and reads its answer, so that an answer is read as it was asked for.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_chat::{Inbox, Syncing, Target};
/// use lunarlight_secret::Secret;
///
/// let room = "!room:example.org";
/// let token = Secret::new("a-token".to_owned());
/// let target = Target::matrix("https://matrix.example.org", token, room)?;
/// let inbox = Inbox::matrix("!deploy", "@bot:example.org")?;
///
/// let first = Syncing::new().wait(Duration::from_secs(20)).messages(50);
/// let request = target.sync(&first)?;
/// # drop(request);
/// let read = inbox.read_sync(room, &first, br#"{"next_batch":"s1"}"#)?;
/// let next = first.since(read.next().clone());
/// assert_eq!(next.begins().map(|cursor| cursor.as_str()), Some("s1"));
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Syncing {
    since: Option<Cursor>,
    wait: Duration,
    messages: usize,
}

impl Syncing {
    /// The first sync: since nothing, waiting for nothing, for
    /// [`SYNC_MESSAGES`] messages of each room.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            since: None,
            wait: Duration::ZERO,
            messages: SYNC_MESSAGES,
        }
    }

    /// The same, of what was said since `since`, where the
    /// [`next`](Synced::next) of an earlier sync begins.
    #[must_use]
    pub fn since(self, since: Cursor) -> Self {
        Self {
            since: Some(since),
            ..self
        }
    }

    /// The same, waiting up to `wait` for a message, at most
    /// [`MOST_SYNC_WAIT_MS`]. The first sync waits for nothing, whatever
    /// is set here.
    #[must_use]
    pub fn wait(self, wait: Duration) -> Self {
        Self {
            wait: wait.min(Duration::from_millis(MOST_SYNC_WAIT_MS)),
            ..self
        }
    }

    /// The same, waiting up to `wait` for a message however long that is,
    /// past [`MOST_SYNC_WAIT_MS`] too: for a caller who knows that nothing
    /// between it and its homeserver cuts an idle connection sooner, and
    /// whose client waits as long for an answer. A homeserver may answer
    /// sooner by a bound of its own.
    #[must_use]
    pub fn wait_as_asked(self, wait: Duration) -> Self {
        Self { wait, ..self }
    }

    /// The same, for the latest `messages` messages of each room: one at
    /// least, as a filter asks for no fewer, and [`MOST_SYNC_MESSAGES`] at
    /// most. A bot that syncs seldom, or in a busy room, asks for more, so
    /// that fewer are passed over between two syncs, and reads as many
    /// times more of the answer.
    #[must_use]
    pub fn messages(self, messages: usize) -> Self {
        Self {
            messages: messages.clamp(1, MOST_SYNC_MESSAGES),
            ..self
        }
    }

    /// Where it begins, none where it is the first.
    #[must_use]
    pub const fn begins(&self) -> Option<&Cursor> {
        self.since.as_ref()
    }

    /// How long it waits for a message: for nothing where it is the first.
    #[must_use]
    pub const fn waits(&self) -> Duration {
        match self.since {
            Some(_) => self.wait,
            None => Duration::ZERO,
        }
    }

    /// How many of each room's messages it asks for at most.
    #[must_use]
    pub const fn most_messages(&self) -> usize {
        self.messages
    }

    /// The most bytes of its answer that are read, where an answer of
    /// [`SYNC_MESSAGES`] messages is read to `bytes`: as many for fewer, and
    /// for more as many times more of what is for the messages, past the
    /// [`MOST_BESIDE_BYTES`] for what lies beside them.
    pub(super) const fn most_bytes(&self, bytes: usize) -> usize {
        if self.messages <= SYNC_MESSAGES {
            return bytes;
        }
        let messages = bytes.saturating_sub(MOST_BESIDE_BYTES) / SYNC_MESSAGES;
        MOST_BESIDE_BYTES.saturating_add(messages.saturating_mul(self.messages))
    }
}

impl Default for Syncing {
    fn default() -> Self {
        Self::new()
    }
}

/// What a sync read: the commands given since the sync before it, in the
/// room or in every room joined, and where the next begins.
#[derive(Debug, Clone)]
pub struct Synced {
    pub(super) interactions: Vec<Interaction>,
    pub(super) next: Cursor,
}

impl Synced {
    /// The commands given, in the order they were given, and
    /// [`Interaction::Unreadable`] for each event among them that cannot be read.
    #[must_use]
    pub fn interactions(&self) -> &[Interaction] {
        &self.interactions
    }

    /// Where the next sync begins.
    #[must_use]
    pub const fn next(&self) -> &Cursor {
        &self.next
    }
}

impl Target {
    /// The request for what was said in the target's room, as `asked` asks
    /// for it: a sync of the room's messages alone, with no presence, state
    /// or account data.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room.
    pub fn sync(&self, asked: &Syncing) -> Result<Request, Error> {
        let (Way::Api { base, place, .. }, Vendor::Matrix) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = sync_url(base, Some(place.as_str()), true, asked);
        Ok(self.reading(url, asked.most_bytes(MOST_SYNC_BYTES)))
    }
}

/// The URL of a sync of the homeserver at `base`, as `asked` asks for it:
/// of the room `room` alone, or of every room joined where it names none,
/// each room's timeline its latest messages where `messages` says so and
/// nothing at all where not, with no presence, state or account data.
pub(super) fn sync_url(base: &str, room: Option<&str>, messages: bool, asked: &Syncing) -> String {
    let none = || New::Object(vec![("types", New::Array(Vec::new()))]);
    let timeline = if messages {
        New::Object(vec![
            ("types", New::Array(vec![New::String(MATRIX_MESSAGE)])),
            ("limit", New::from(asked.messages)),
        ])
    } else {
        none()
    };
    let mut within = Vec::new();
    if let Some(room) = room {
        within.push(("rooms", New::Array(vec![New::String(room)])));
    }
    within.extend([
        ("timeline", timeline),
        ("state", none()),
        ("ephemeral", none()),
        ("account_data", none()),
    ]);
    let filter = New::Object(vec![
        ("presence", none()),
        ("account_data", none()),
        ("room", New::Object(within)),
    ])
    .compact();
    let waited = asked.waits().as_millis();
    let mut url = format!(
        "{base}/_matrix/client/v3/sync?filter={}&timeout={waited}",
        escaped(&filter)
    );
    if let Some(since) = asked.begins() {
        url.push_str("&since=");
        url.push_str(&escaped(since.as_str()));
    }
    url
}

impl Inbox {
    /// What `body`, the answer to the sync `asked` asked for, says of the
    /// room `room`: each command
    /// given in it, read as a transaction's are, those that start with the
    /// inbox's prefix, from anyone but its own user, an edit passed over;
    /// and where the next sync begins. The answer to the first sync gives
    /// no command. An event that cannot be read is
    /// [`Interaction::Unreadable`] in its place, and the next sync begins after
    /// it as after any other.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix; [`Kind::BadPlace`]
    /// where `room` is not a room's id; [`Kind::Unread`] where `body` is
    /// longer than [`sync`](Target::sync) reads, or is no sync's answer.
    pub fn read_sync(&self, room: &str, asked: &Syncing, body: &[u8]) -> Result<Synced, Error> {
        let Taking::Matrix { prefix, own, rules } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, self.vendor()));
        };
        let word = rules.word(prefix);
        if !room_id(room) {
            return Err(Error::of(Kind::BadPlace, Vendor::Matrix));
        }
        let unread = || Error::of(Kind::Unread, Vendor::Matrix);
        let most = asked.most_bytes(MOST_SYNC_BYTES);
        let page = itemised(body, most, &timeline(Toward::Named(room))).ok_or_else(unread)?;
        let read = page.outer().map_err(|_| unread())?;
        let answer = read.root();
        let next = text_at(&answer, "next_batch")
            .filter(|next| !next.is_empty())
            .ok_or_else(unread)?;
        let events = at(&answer, "rooms")
            .and_then(|rooms| at(&rooms, "join"))
            .and_then(|joined| at(&joined, room))
            .map_or_else(|| Some(Vec::new()), |joined| timeline_events(&joined))
            .ok_or_else(unread)?;
        let interactions = match asked.begins() {
            Some(_) => events
                .iter()
                .filter_map(|event| said(word, own, Some(room), &page, event))
                .collect(),
            None => Vec::new(),
        };
        Ok(Synced {
            interactions,
            next: Cursor::new(next),
        })
    }
}

/// The way from a sync's answer to the events of the timeline of `room`, a
/// room joined, or of each.
pub(super) const fn timeline(room: Toward<'_>) -> [Toward<'_>; 5] {
    [
        Toward::Named("rooms"),
        Toward::Named("join"),
        room,
        Toward::Named("timeline"),
        Toward::Named("events"),
    ]
}

/// The events of the timeline of `room`, a room a sync names as joined.
/// A sync leaves out a room nothing happened in, and its timeline, or the
/// timeline's events, where there are none; but events written as no list
/// are nothing read, not none, or the commands they hold would be lost.
pub(super) fn timeline_events<'a>(room: &Node<'a>) -> Option<Vec<Node<'a>>> {
    at(room, "timeline").map_or_else(
        || Some(Vec::new()),
        |line| optional_list_at(&line, "events"),
    )
}

#[cfg(test)]
mod tests;
