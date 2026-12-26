//! What the store holds at one key: until when the value is good, on a line
//! of its own, and then the value.

use jiff::Timestamp;

/// What the first line starts with, which tells an entry from anything else
/// kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-cache 1";

/// Until when a value may be served: as it is, while it is worked out again,
/// and where that fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Until {
    pub(crate) fresh: Timestamp,
    pub(crate) again: Timestamp,
    pub(crate) error: Timestamp,
}

impl Until {
    /// The instant after which it is served in no way.
    pub(crate) fn end(self) -> Timestamp {
        self.fresh.max(self.again).max(self.error)
    }
}

/// `value`, good until `until`, as the store keeps it.
pub(crate) fn written(until: Until, value: &[u8]) -> Vec<u8> {
    let [fresh, again, error] =
        [until.fresh, until.again, until.error].map(Timestamp::as_millisecond);
    let mut entry = format!("{MARK} {fresh} {again} {error}\n").into_bytes();
    entry.extend_from_slice(value);
    entry
}

/// The mark left where a value was forgotten, until `until`: an entry that
/// holds none.
///
/// It is there so that a value that was being worked out as it was forgotten
/// is not kept after: that value is written on the condition that nothing
/// was written since it was looked for.
pub(crate) fn forgotten(until: Timestamp) -> Vec<u8> {
    format!("{MARK} forgotten {}\n", until.as_millisecond()).into_bytes()
}

/// What an entry says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry<'a> {
    /// A value, and until when it is good.
    Value(Until, &'a [u8]),
    /// The mark of one that was forgotten, and until when it is needed.
    Forgotten(Timestamp),
}

impl Entry<'_> {
    /// The instant after which nothing needs it.
    pub(crate) fn end(self) -> Timestamp {
        match self {
            Self::Value(until, _) => until.end(),
            Self::Forgotten(until) => until,
        }
    }
}

/// What `entry` says, or nothing where it is no entry.
pub(crate) fn read(entry: &[u8]) -> Option<Entry<'_>> {
    let at = entry.iter().position(|byte| *byte == b'\n')?;
    let (line, value) = entry.split_at_checked(at)?;
    let line = std::str::from_utf8(line).ok()?;
    let said = line.strip_prefix(MARK)?.strip_prefix(' ')?;
    if let Some(until) = said.strip_prefix("forgotten ") {
        return Some(Entry::Forgotten(instant(until)?));
    }
    let mut instants = said.split(' ').map(instant);
    let until = Until {
        fresh: instants.next()??,
        again: instants.next()??,
        error: instants.next()??,
    };
    if instants.next().is_some() {
        return None;
    }
    // The line's own end is not the value's.
    Some(Entry::Value(until, value.get(1..)?))
}

/// The instant `text` writes in milliseconds.
fn instant(text: &str) -> Option<Timestamp> {
    Timestamp::from_millisecond(text.parse().ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millisecond: i64) -> Timestamp {
        Timestamp::from_millisecond(millisecond).unwrap()
    }

    fn until(fresh: i64, again: i64, error: i64) -> Until {
        Until {
            fresh: at(fresh),
            again: at(again),
            error: at(error),
        }
    }

    #[test]
    fn a_value_is_read_as_it_was_written() {
        let good = until(1000, 2000, -3000);
        let entry = written(good, b"a\nb");
        assert_eq!(entry, b"lunarlight-cache 1 1000 2000 -3000\na\nb");
        assert_eq!(read(&entry), Some(Entry::Value(good, b"a\nb")));
        let empty = written(good, b"");
        assert_eq!(read(&empty), Some(Entry::Value(good, b"")));
    }

    #[test]
    fn a_mark_is_read_as_it_was_written() {
        let entry = forgotten(at(5));
        assert_eq!(entry, b"lunarlight-cache 1 forgotten 5\n");
        assert_eq!(read(&entry), Some(Entry::Forgotten(at(5))));
        assert_eq!(Entry::Forgotten(at(5)).end(), at(5));
    }

    #[test]
    fn an_entry_ends_with_its_last_lifetime() {
        assert_eq!(Entry::Value(until(3, 1, 2), b"").end(), at(3));
        assert_eq!(Entry::Value(until(1, 3, 2), b"").end(), at(3));
        assert_eq!(Entry::Value(until(1, 2, 3), b"").end(), at(3));
    }

    #[test]
    fn what_is_no_entry_is_none() {
        for other in [
            "",
            "lunarlight-cache 1 1 2 3",
            "lunarlight-cache 2 1 2 3\nx",
            "lunarlight-cache 11 2 3\nx",
            "lunarlight-cache 1 1 2\nx",
            "lunarlight-cache 1 1 2 3 4\nx",
            "lunarlight-cache 1 1 2 x\nx",
            "lunarlight-cache 1 1 2 9223372036854775807\nx",
            "lunarlight-cache 1 forgotten x\n",
            "{\"value\": 1}\n",
        ] {
            assert_eq!(read(other.as_bytes()), None, "{other}");
        }
        assert_eq!(read(b"\xff\nx"), None);
    }
}
