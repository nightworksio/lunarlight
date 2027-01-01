//! What a queue writes in its store, and how it is read back: a message, an
//! entry of the index of those that wait, and the mark of one that is done.

use super::MARK;
use crate::name::MessageId;
use crate::tries::{Aside, AsideKind};

/// The bit that turns the order of instants into that of their digits: with it
/// flipped, the earliest instant is the least number.
const SIGN: u64 = 1 << 63;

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
        let (word, at, reason) = match &self.state {
            State::Waiting(due) => ("waiting", due, ""),
            State::Done(at) => ("done", at, ""),
            State::Aside(at, aside) => (aside.kind().name(), at, aside.reason()),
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
            instant(self.at),
            instant(self.sent_at),
            id,
            instant(self.claims),
        ]
    }

    /// The entry whose key is `key`, under `under`, where it is one this crate
    /// writes.
    pub(super) fn read(under: &[String], key: &[String]) -> Option<Self> {
        let [at, sent_at, id, claims] = key.strip_prefix(under)? else {
            return None;
        };
        Some(Self {
            at: read_instant(at)?,
            sent_at: read_instant(sent_at)?,
            id: MessageId::new(id).ok()?,
            claims: read_instant(claims)?,
        })
    }
}

/// `at` as sixteen lower-case hexadecimal digits, which every store orders as
/// the instants are ordered: they are of one length, and are letters and
/// digits, which a store's name of a key keeps as they are.
pub(super) fn instant(at: i64) -> String {
    let number = at.cast_unsigned() ^ SIGN;
    format!("{number:016x}")
}

/// The instant `digits` is, where [`instant`] wrote them: any other way of
/// writing it would stand elsewhere in the store's order.
pub(super) fn read_instant(digits: &str) -> Option<i64> {
    let is_written = digits.len() == 16
        && digits
            .bytes()
            .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'));
    if !is_written {
        return None;
    }
    let number = u64::from_str_radix(digits, 16).ok()?;
    Some((number ^ SIGN).cast_signed())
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
