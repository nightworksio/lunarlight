//! Every room a Matrix bot is joined to, read through its own sync, and an
//! inbox that is told its user by localpart.
//!
//! A bot that is invited into rooms as it goes names no one room to
//! listen in: it syncs all it is joined to, and each command read says
//! the room it was given in, which its answer goes to.
//!
//! An application service is registered under a localpart, and learns the
//! server's name, and so its user's whole id, when the homeserver first
//! answers it. Until then every user of that localpart is its own: one
//! of another server gives it no command, which costs it nothing, and
//! nothing is believed to be its own on a localpart's word:
//! [`Inbox::read_press`] reads none of its answers until the whole id is
//! known.

use std::time::Duration;

use lunarlight_http::Request;
use lunarlight_json::Node;

use super::matrix::{Own, command};
use super::sync::{Synced, sync_url};
use super::{Inbox, Interaction, Taking, document, user_id};
use crate::answer::MOST_ID_BYTES;
use crate::error::{Error, Kind};
use crate::history::{Account, Cursor, at, text_at};
use crate::target::{Target, Way, room_id};
use crate::vendor::Vendor;

/// The most bytes of the answer to a sync of every room joined that is
/// read: as a page of a room's history, which holds the latest messages
/// of a room at their longest three times over.
pub const MOST_JOINED_BYTES: usize = 4 * 1024 * 1024;

impl Target {
    /// The request for what was said since `since` in every room the
    /// target's user is joined to, waiting up to `wait` for a message, at
    /// most [`MOST_SYNC_WAIT_MS`](super::MOST_SYNC_WAIT_MS): a
    /// [`sync`](Self::sync) that names no room, each room's timeline its
    /// latest [`SYNC_MESSAGES`](super::SYNC_MESSAGES).
    ///
    /// The first sync, which names no `since`, waits for nothing and asks
    /// for no message at all, as none of them is read: it answers where
    /// the next begins, however many rooms there are.
    ///
    /// An answer longer than [`MOST_JOINED_BYTES`] is not read, and the
    /// same sync asked again is as long. The sync after it is a first
    /// one, which passes over what was said meanwhile.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room's.
    pub fn sync_joined(&self, since: Option<&Cursor>, wait: Duration) -> Result<Request, Error> {
        let (Way::Api { base, .. }, Vendor::Matrix) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = sync_url(base, None, since.is_some(), since, wait);
        Ok(self.reading(url, MOST_JOINED_BYTES))
    }
}

impl Inbox {
    /// The Matrix messages that begin with the word `prefix`, as
    /// [`matrix`](Self::matrix) takes them, from anyone but the users of
    /// the localpart `localpart`, which an application service is
    /// registered under before it knows its server's name.
    /// [`owned_by`](Self::owned_by) tells it the whole id.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCommand`] as [`matrix`](Self::matrix) refuses a prefix;
    /// [`Kind::BadId`] where `localpart` is empty, longer than
    /// [`MOST_ID_BYTES`], or holds a `:` or a byte that is not printable
    /// ASCII.
    pub fn matrix_local(prefix: &str, localpart: &str) -> Result<Self, Error> {
        let inbox = Self::matrix_of(prefix, Own::Local(localpart.to_owned()))?;
        let named = (1..=MOST_ID_BYTES).contains(&localpart.len())
            && localpart
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b':');
        if !named {
            return Err(Error::of(Kind::BadId, Vendor::Matrix));
        }
        Ok(inbox)
    }

    /// The same inbox, its own user `account`, as
    /// [`read_whoami`](Target::read_whoami) read it: the whole id of the
    /// user it knew by localpart or by id.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix;
    /// [`Kind::BadId`] where `account` is another vendor's, is not a
    /// Matrix user's id, or is not the user the inbox was made for.
    pub fn owned_by(self, account: &Account) -> Result<Self, Error> {
        let vendor = self.vendor();
        let Taking::Matrix { prefix, own } = self.taking else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        let id = account
            .id()
            .filter(|id| account.vendor() == Vendor::Matrix && user_id(id) && own.sent(id))
            .ok_or_else(|| Error::of(Kind::BadId, Vendor::Matrix))?;
        let own = Own::Id(id.to_owned());
        Ok(Self {
            taking: Taking::Matrix { prefix, own },
        })
    }

    /// What the answer `body` to a [`sync_joined`](Target::sync_joined)
    /// says: each command given in a room joined, read as
    /// [`read_sync`](Self::read_sync) reads one room's, with the room as
    /// its [`place`](super::Command::place), room by room in the order
    /// the answer names them; and where the next sync begins. The answer
    /// to the first sync, asked with no `since`, gives no command.
    ///
    /// A room whose name is not a room's id gives none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix;
    /// [`Kind::Unread`] where `body` is longer than [`MOST_JOINED_BYTES`]
    /// or is no sync's answer.
    pub fn read_joined(&self, since: Option<&Cursor>, body: &[u8]) -> Result<Synced, Error> {
        let Taking::Matrix { prefix, own } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, self.vendor()));
        };
        let unread = || Error::of(Kind::Unread, Vendor::Matrix);
        let read = document(body, MOST_JOINED_BYTES).ok_or_else(unread)?;
        let answer = read.root();
        let next = text_at(&answer, "next_batch")
            .filter(|next| !next.is_empty())
            .ok_or_else(unread)?;
        let joined = at(&answer, "rooms").and_then(|rooms| at(&rooms, "join"));
        let mut interactions: Vec<Interaction> = Vec::new();
        for room in joined.iter().flat_map(Node::children) {
            let name = room.name();
            let events = at(&room, "timeline").and_then(|timeline| at(&timeline, "events"));
            let given = events.iter().flat_map(Node::children);
            if since.is_some() && room_id(name) {
                interactions.extend(given.filter_map(|event| command(prefix, own, name, &event)));
            }
        }
        Ok(Synced {
            interactions,
            next: Cursor::new(next),
        })
    }
}

#[cfg(test)]
mod tests;
