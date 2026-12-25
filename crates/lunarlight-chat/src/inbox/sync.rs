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
use lunarlight_json::{New, Node};

use super::matrix::command;
use super::{Inbox, Interaction, Taking, document};
use crate::act::segment;
use crate::error::{Error, Kind};
use crate::history::{Cursor, at, text_at};
use crate::request::MATRIX_MESSAGE;
use crate::target::{Target, Way, room_id};
use crate::vendor::Vendor;

/// The most bytes of a sync's answer that is read: the room's latest
/// [`SYNC_MESSAGES`] messages, each within an event's 65,536 bytes, and
/// what the filter cannot leave out of the rest.
pub const MOST_SYNC_BYTES: usize = 2 * 1024 * 1024;
/// How many of the room's messages one sync asks for at most: more given
/// between two syncs than this are passed over, as the timeline says it is
/// limited.
pub const SYNC_MESSAGES: usize = 20;
/// The longest a sync waits for a message, in milliseconds: within the
/// minute a proxy commonly holds an idle connection open, so that a wait
/// that finds nothing is answered, and not cut.
pub const MOST_SYNC_WAIT_MS: u64 = 30_000;

/// What a sync read: the commands given since the sync before it, in the
/// room or in every room joined, and where the next begins.
#[derive(Debug, Clone)]
pub struct Synced {
    pub(super) interactions: Vec<Interaction>,
    pub(super) next: Cursor,
}

impl Synced {
    /// The commands given, in the order they were given.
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
    /// The request for what was said in the target's room since `since`,
    /// waiting up to `wait` for a message, at most [`MOST_SYNC_WAIT_MS`]:
    /// a sync of the room's messages alone, its timeline the latest
    /// [`SYNC_MESSAGES`], with no presence, state or account data. The
    /// first sync, which names no `since`, waits for nothing.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room.
    pub fn sync(&self, since: Option<&Cursor>, wait: Duration) -> Result<Request, Error> {
        let (Way::Api { base, place, .. }, Vendor::Matrix) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = sync_url(base, Some(place.as_str()), true, since, wait);
        Ok(self.reading(url, MOST_SYNC_BYTES))
    }
}

/// The URL of a sync of the homeserver at `base` since `since`, waiting up
/// to `wait`, at most [`MOST_SYNC_WAIT_MS`], and for nothing where it is
/// the first: of the room `room` alone, or of every room joined where it
/// names none, each room's timeline its latest [`SYNC_MESSAGES`] messages
/// where `messages` says so and nothing at all where not, with no
/// presence, state or account data.
pub(super) fn sync_url(
    base: &str,
    room: Option<&str>,
    messages: bool,
    since: Option<&Cursor>,
    wait: Duration,
) -> String {
    let limit = SYNC_MESSAGES.to_string();
    let none = || New::Object(vec![("types", New::Array(Vec::new()))]);
    let timeline = if messages {
        New::Object(vec![
            ("types", New::Array(vec![New::String(MATRIX_MESSAGE)])),
            ("limit", New::Number(&limit)),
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
    let waited = since.map_or(0, |_| {
        u64::try_from(wait.as_millis())
            .unwrap_or(u64::MAX)
            .min(MOST_SYNC_WAIT_MS)
    });
    let mut url = format!(
        "{base}/_matrix/client/v3/sync?filter={}&timeout={waited}",
        segment(&filter)
    );
    if let Some(since) = since {
        url.push_str("&since=");
        url.push_str(&segment(since.as_str()));
    }
    url
}

impl Inbox {
    /// What the sync answer `body` says of the room `room`: each command
    /// given in it, read as a transaction's are, those that start with the
    /// inbox's prefix, from anyone but its own user, an edit passed over;
    /// and where the next sync begins. The answer to the first sync, asked
    /// with no `since`, gives no command.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix; [`Kind::BadPlace`]
    /// where `room` is not a room's id; [`Kind::Unread`] where `body` is
    /// longer than [`MOST_SYNC_BYTES`] or is no sync's answer.
    pub fn read_sync(
        &self,
        room: &str,
        since: Option<&Cursor>,
        body: &[u8],
    ) -> Result<Synced, Error> {
        let Taking::Matrix { prefix, own } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, self.vendor()));
        };
        if !room_id(room) {
            return Err(Error::of(Kind::BadPlace, Vendor::Matrix));
        }
        let unread = || Error::of(Kind::Unread, Vendor::Matrix);
        let read = document(body, MOST_SYNC_BYTES).ok_or_else(unread)?;
        let answer = read.root();
        let next = text_at(&answer, "next_batch")
            .filter(|next| !next.is_empty())
            .ok_or_else(unread)?;
        let events: Vec<Node<'_>> = at(&answer, "rooms")
            .and_then(|rooms| at(&rooms, "join"))
            .and_then(|joined| at(&joined, room))
            .and_then(|joined| at(&joined, "timeline"))
            .and_then(|timeline| at(&timeline, "events"))
            .map(|events| events.children().collect())
            .unwrap_or_default();
        let interactions = match since {
            Some(_) => events
                .iter()
                .filter_map(|event| command(prefix, own, room, event))
                .collect(),
            None => Vec::new(),
        };
        Ok(Synced {
            interactions,
            next: Cursor::new(next),
        })
    }
}

#[cfg(test)]
mod tests;
