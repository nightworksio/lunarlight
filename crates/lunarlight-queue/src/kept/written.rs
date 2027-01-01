//! What a queue writes in its store, and how it is read back: a message, an
//! entry of the index of those that wait, and the mark of one that is done.

use lunarlight_store::due::{digits, instant};

use super::MARK;
use crate::name::MessageId;
use crate::tries::{Aside, AsideKind};

/// Where a message stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum State {
    /// It waits, and is due at the instant.
    Waiting(i64),
    /// Its work was done at the instant, and it is about to be let go of.
    Done(i64),
    /// It was set aside at the instant, for the reason.
    Aside(i64, Aside),
}

/// A message as it is kept.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) state: State,
    /// How many tries were claimed.
    pub(super) attempts: u32,
    /// The number of its latest claim. The first is one more than the instant
    /// it was sent at, so that a message let go of and sent again has none of
    /// its earlier numbers.
    pub(super) claims: i64,
    pub(super) sent_at: i64,
    pub(super) body: String,
}

impl Row {
    /// Its value: a line of what is told of it, the reason it was set aside
    /// for where it was, by its length, and its body.
    pub(super) fn written(&self) -> Vec<u8> {
        self.saying(self.reason())
    }

    /// The reason it was set aside for, or nothing where it was not.
    pub(super) fn reason(&self) -> &str {
        match &self.state {
            State::Waiting(_) | State::Done(_) => "",
            State::Aside(_, aside) => aside.reason(),
        }
    }

    /// Its value, with `reason` as the one it was set aside for.
    pub(super) fn saying(&self, reason: &str) -> Vec<u8> {
        let (word, at) = match &self.state {
            State::Waiting(due) => ("waiting", due),
            State::Done(at) => ("done", at),
            State::Aside(at, aside) => (aside.kind().name(), at),
        };
        let Self {
            attempts,
            claims,
            sent_at,
            body,
            ..
        } = self;
        let length = reason.len();
        format!("{MARK} {word} {at} {attempts} {claims} {sent_at} {length}\n{reason}{body}")
            .into_bytes()
    }

    /// The message `value` keeps, or none where this crate wrote no such value.
    pub(super) fn read(value: &[u8]) -> Option<Self> {
        let (line, rest) = std::str::from_utf8(value).ok()?.split_once('\n')?;
        let words: Vec<&str> = line.split(' ').collect();
        let [mark, word, at, attempts, claims, sent_at, length] = words.as_slice() else {
            return None;
        };
        if *mark != MARK {
            return None;
        }
        let at = at.parse().ok()?;
        let (reason, body) = rest.split_at_checked(length.parse().ok()?)?;
        let state = match *word {
            "waiting" => State::Waiting(at),
            "done" => State::Done(at),
            kind => State::Aside(at, Aside::new(AsideKind::named(kind)?, reason)),
        };
        Some(Self {
            state,
            attempts: attempts.parse().ok()?,
            claims: claims.parse().ok()?,
            sent_at: sent_at.parse().ok()?,
            body: body.to_owned(),
        })
    }
}

/// An entry of the index of a queue's messages that wait: the instant one is
/// due, the instant it was sent, its id and the number of its latest claim, in
/// the order a claim takes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Due {
    pub(super) at: i64,
    pub(super) sent_at: i64,
    pub(super) id: MessageId,
    pub(super) claims: i64,
}

impl Due {
    /// The entry of the message `id` as `row` keeps it, where it waits.
    pub(super) fn of(id: &MessageId, row: &Row) -> Option<Self> {
        let State::Waiting(at) = row.state else {
            return None;
        };
        Some(Self {
            at,
            sent_at: row.sent_at,
            id: id.clone(),
            claims: row.claims,
        })
    }

    /// The parts of its key after those of its queue's index.
    pub(super) fn parts(&self) -> [String; 4] {
        let id = self.id.as_str().to_owned();
        [
            digits(self.at),
            digits(self.sent_at),
            id,
            digits(self.claims),
        ]
    }

    /// The entry whose key is `key`, under `under`, where it is one this crate
    /// writes.
    pub(super) fn read(under: &[String], key: &[String]) -> Option<Self> {
        let [at, sent_at, id, claims] = key.strip_prefix(under)? else {
            return None;
        };
        Some(Self {
            at: instant(at)?,
            sent_at: instant(sent_at)?,
            id: MessageId::new(id).ok()?,
            claims: instant(claims)?,
        })
    }
}

/// The id of the message whose key is `key`, under `under`, where it is one:
/// a key with more parts, or whose last part is no id, is another program's.
pub(super) fn only_id(under: &[String], key: &[String]) -> Option<MessageId> {
    let [id] = key.strip_prefix(under)? else {
        return None;
    };
    MessageId::new(id).ok()
}

/// The instant the mark `value` says the work was done at.
pub(super) fn done_at(value: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(value).ok()?;
    text.strip_prefix(MARK)?.strip_prefix(' ')?.parse().ok()
}
