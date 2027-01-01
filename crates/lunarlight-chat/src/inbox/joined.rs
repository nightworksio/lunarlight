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

use lunarlight_http::Request;
use lunarlight_json::Node;

use super::matrix::{Own, apart, said};
use super::sync::{
    MOST_BESIDE_BYTES, MOST_MESSAGE_BYTES, SYNC_MESSAGES, Synced, Syncing, sync_url, timeline,
    timeline_events,
};
use super::{CommandRules, Inbox, Interaction, Taking, user_id};
use crate::answer::MOST_ID_BYTES;
use crate::apart::Step;
use crate::error::{Error, Kind};
use crate::history::{Account, Cursor, at, text_at};
use crate::target::{Target, room_id};
use crate::vendor::Vendor;

/// The most bytes of the answer to a sync of every room joined that is
/// read, 31 MiB: the latest messages of four rooms at their longest, at 5 MiB
/// each, or of many more at the length messages have, and the 11 MiB
/// [`MOST_SYNC_BYTES`](super::MOST_SYNC_BYTES) keeps for what the filter
/// cannot leave out. An answer to a sync that asks for more than
/// [`SYNC_MESSAGES`] of each room is read to as many times more for its
/// messages.
pub const MOST_JOINED_BYTES: usize = MOST_BESIDE_BYTES + 4 * SYNC_MESSAGES * MOST_MESSAGE_BYTES;

impl Target {
    /// The request for what was said in every room the target's user is
    /// joined to, as `asked` asks for it: a [`sync`](Self::sync) that names
    /// no room.
    ///
    /// The first sync asks for no message at all, as none of them is read:
    /// it answers where the next begins, however many rooms there are.
    ///
    /// An answer longer than [`MOST_JOINED_BYTES`], or than what more
    /// messages take, is not read, and the same sync asked again is as long,
    /// so a caller whose syncs go unread asks for fewer messages: down to one
    /// of each room, which is shorter by nineteen parts in twenty. The first
    /// sync again passes over what was said meanwhile.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target is not a Matrix room's.
    pub fn sync_joined(&self, asked: &Syncing) -> Result<Request, Error> {
        let (Some(base), Vendor::Matrix) = (self.api_base(), self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = sync_url(base, None, asked.begins().is_some(), asked);
        Ok(self.reading(url, asked.most_bytes(MOST_JOINED_BYTES)))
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
        Self::matrix_local_with(prefix, localpart, CommandRules::new())
    }

    /// The same messages as [`matrix_local`](Self::matrix_local), read as
    /// `rules` say.
    ///
    /// # Errors
    ///
    /// As [`matrix_local`](Self::matrix_local), a prefix held to the length
    /// of `rules`.
    pub fn matrix_local_with(
        prefix: &str,
        localpart: &str,
        rules: CommandRules,
    ) -> Result<Self, Error> {
        let inbox = Self::matrix_of(prefix, Own::Local(localpart.to_owned()), rules)?;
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
        let Taking::Matrix { prefix, own, rules } = self.taking else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        let id = account
            .id()
            .filter(|id| account.vendor() == Vendor::Matrix && user_id(id) && own.sent(id))
            .ok_or_else(|| Error::of(Kind::BadId, Vendor::Matrix))?;
        let own = Own::Id(id.to_owned());
        Ok(Self {
            taking: Taking::Matrix { prefix, own, rules },
            key: self.key,
        })
    }

    /// What `body`, the answer to the [`sync_joined`](Target::sync_joined)
    /// that `asked` asked for, says: each command given in a room joined, read as
    /// [`read_sync`](Self::read_sync) reads one room's, with the room as
    /// its [`place`](super::Command::place), room by room in the order
    /// the answer names them; and where the next sync begins. The answer
    /// to the first sync gives no command, and an event that cannot be read
    /// is [`Interaction::Unreadable`], as it is there.
    ///
    /// A room whose name is not a room's id gives none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for every service but Matrix;
    /// [`Kind::Unread`] where `body` is longer than
    /// [`sync_joined`](Target::sync_joined) reads, or is no sync's answer.
    pub fn read_joined(&self, asked: &Syncing, body: &[u8]) -> Result<Synced, Error> {
        let Taking::Matrix { prefix, own, rules } = &self.taking else {
            return Err(Error::of(Kind::Unsupported, self.vendor()));
        };
        let word = rules.word(prefix);
        let unread = || Error::of(Kind::Unread, Vendor::Matrix);
        let most = asked.most_bytes(MOST_JOINED_BYTES);
        let apart = apart(body, most, &timeline(Step::Each)).ok_or_else(unread)?;
        let read = apart.outer().ok_or_else(unread)?;
        let answer = read.root();
        let next = text_at(&answer, "next_batch")
            .filter(|next| !next.is_empty())
            .ok_or_else(unread)?;
        let joined = at(&answer, "rooms").and_then(|rooms| at(&rooms, "join"));
        let mut interactions: Vec<Interaction> = Vec::new();
        for room in joined.iter().flat_map(Node::children) {
            let name = room.name();
            let given = timeline_events(&room).ok_or_else(unread)?;
            if asked.begins().is_some() && room_id(name) {
                interactions.extend(
                    given
                        .iter()
                        .filter_map(|event| said(word, own, Some(name), &apart, event)),
                );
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
