//! The records of a pax header: what it says of the entry after it.

use lunarlight_bytes::decimal;

use crate::Time;

/// What the records of a pax header say that this reader takes.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Records<'a> {
    /// The entry's path, where one is given and is not empty.
    pub(crate) path: Option<&'a [u8]>,
    /// How many bytes the entry holds.
    pub(crate) size: Option<u64>,
    /// Whose the entry is and when it was changed, each where it is a number.
    pub(crate) user: Option<u64>,
    pub(crate) group: Option<u64>,
    pub(crate) modified: Option<Time>,
    /// The name of a sparse file, which its path is not.
    pub(crate) sparse_name: Option<&'a [u8]>,
    /// Whether a record is one of GNU's about a sparse file, whose bytes
    /// are laid out as this reader does not read them.
    pub(crate) sparse: bool,
}

/// The records `data` holds, each `<length> <key>=<value>` and a line end,
/// the length that of the whole record in bytes, its own digits among
/// them; nothing where `data` is not written so.
///
/// A record later in `data` is read over one before it of the same key. A
/// key this reader does not take is passed over, as a link's target is, and
/// so is an owner or a time that is no number: the header's own is left.
pub(crate) fn read(data: &[u8]) -> Option<Records<'_>> {
    let mut records = Records::default();
    let mut rest = data;
    while !rest.is_empty() {
        let space = rest.iter().position(|byte| *byte == b' ')?;
        let length = usize::try_from(decimal(rest.get(..space)?, u64::MAX)?).ok()?;
        let record = rest.get(..length)?;
        // A length that stops short of the space ends before the record's
        // body starts, and is refused here.
        let body = record.get(space.saturating_add(1)..)?.strip_suffix(b"\n")?;
        let equals = body.iter().position(|byte| *byte == b'=')?;
        let (key, value) = (body.get(..equals)?, body.get(equals.saturating_add(1)..)?);
        match key {
            // pax reads an empty value as the key taken back.
            b"path" => records.path = Some(value).filter(|path| !path.is_empty()),
            b"size" => records.size = Some(decimal(value, u64::MAX)?),
            b"uid" => records.user = decimal(value, u64::MAX),
            b"gid" => records.group = decimal(value, u64::MAX),
            b"mtime" => records.modified = time(value),
            key if key.starts_with(b"GNU.sparse.") => {
                records.sparse = true;
                if key == b"GNU.sparse.name" {
                    records.sparse_name = Some(value).filter(|name| !name.is_empty());
                }
            }
            _ => {}
        }
        rest = rest.get(length..)?;
    }
    Some(records)
}

/// How many digits of a second a time is held to.
const DIGITS: usize = 9;

/// The time `value` says: seconds after 1970 in decimal, with a `-` before
/// one that is before it, and parts of a second after a `.`, of which those
/// past a billionth are left out.
fn time(value: &[u8]) -> Option<Time> {
    let (back, value) = match value.strip_prefix(b"-") {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    let mut parts = value.splitn(2, |byte| *byte == b'.');
    let whole = decimal(parts.next()?, u64::MAX)?;
    let nanos = match parts.next() {
        None => 0,
        Some(part) => {
            if !part.iter().all(u8::is_ascii_digit) {
                return None;
            }
            let mut digits = [b'0'; DIGITS];
            for (digit, said) in digits.iter_mut().zip(part) {
                *digit = *said;
            }
            u32::try_from(decimal(&digits, u64::MAX)?).ok()?
        }
    };
    if back {
        Time::before(whole, nanos)
    } else {
        Time::new(i64::try_from(whole).ok()?, nanos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(path: Option<&[u8]>, size: Option<u64>, sparse: bool) -> Records<'_> {
        Records {
            path,
            size,
            sparse,
            ..Records::default()
        }
    }

    #[test]
    fn a_record_is_its_length_a_key_and_a_value() {
        assert_eq!(read(b""), Some(records(None, None, false)));
        assert_eq!(
            read(b"12 path=a/b\n"),
            Some(records(Some(b"a/b"), None, false))
        );
        assert_eq!(read(b"11 size=42\n"), Some(records(None, Some(42), false)));
        assert_eq!(
            read(b"12 path=a/b\n11 size=42\n20 atime=1700000000\n"),
            Some(records(Some(b"a/b"), Some(42), false))
        );
        // A value holds what it holds, a `=`, a space and a line end too.
        assert_eq!(
            read(b"15 path=a=b \nc\n"),
            Some(records(Some(b"a=b \nc"), None, false))
        );
    }

    #[test]
    fn a_later_record_is_read_over_an_earlier_and_an_empty_path_takes_it_back() {
        assert_eq!(
            read(b"10 path=a\n10 path=b\n9 size=1\n9 size=2\n"),
            Some(records(Some(b"b"), Some(2), false))
        );
        assert_eq!(
            read(b"10 path=a\n8 path=\n"),
            Some(records(None, None, false))
        );
    }

    #[test]
    fn a_record_of_a_sparse_file_is_told_and_any_other_key_passed_over() {
        assert_eq!(
            read(b"22 GNU.sparse.major=1\n"),
            Some(records(None, None, true))
        );
        assert_eq!(
            read(b"21 GNU.sparse.size=9\n10 path=a\n"),
            Some(records(Some(b"a"), None, true))
        );
        // A key that only starts as one of theirs is no record of theirs.
        assert_eq!(read(b"16 GNU.sparse=1\n"), Some(records(None, None, false)));
        assert_eq!(
            read(b"17 linkpath=/etc\n"),
            Some(records(None, None, false))
        );
    }

    #[test]
    fn what_is_not_written_as_a_record_is_none() {
        for data in [
            &b"path=a\n"[..],
            b"10path=a\n",
            b" path=a\n",
            b"x path=a\n",
            b"0 path=a\n",
            b"1 path=a\n",
            b"2 path=a\n",
            // One byte short of its line end, and one past it.
            b"8 path=a\n",
            b"11 path=a\n",
            b"10 path=a.",
            b"10 path a\n",
            b"7 path\n",
            b"10 size=x\n",
            b"8 size=\n",
            b"10 path=a\n ",
            b"10 path=a\nx",
            b"99999999999999999999999 path=a\n",
            b"29 size=18446744073709551616\n",
        ] {
            assert_eq!(read(data), None, "{}", String::from_utf8_lossy(data));
        }
    }

    #[test]
    fn a_number_is_decimal_digits_within_a_u64() {
        let decimal = |digits: &[u8]| decimal(digits, u64::MAX);
        assert_eq!(decimal(b"0"), Some(0));
        assert_eq!(decimal(b"007"), Some(7));
        assert_eq!(decimal(b"18446744073709551615"), Some(u64::MAX));
        for none in [
            &b""[..],
            b"18446744073709551616",
            b"184467440737095516150",
            b"-1",
            b"+1",
            b"1 ",
            b"7f",
        ] {
            assert_eq!(decimal(none), None, "{}", String::from_utf8_lossy(none));
        }
    }

    #[test]
    fn an_owner_and_a_time_are_told_and_one_that_is_none_is_passed_over() {
        let told = read(b"12 uid=1000\n11 gid=100\n22 mtime=1700000000.5\n").unwrap();
        assert_eq!((told.user, told.group), (Some(1000), Some(100)));
        assert_eq!(told.modified, Time::new(1_700_000_000, 500_000_000));
        let untold = read(b"8 uid=x\n8 gid=-\n11 mtime=x\n").unwrap();
        assert_eq!(untold, records(None, None, false));
    }

    #[test]
    fn a_time_is_seconds_with_a_sign_and_parts() {
        for (value, seconds, nanos) in [
            (&b"0"[..], 0, 0),
            (b"1.5", 1, 500_000_000),
            (b"1.", 1, 0),
            (b"1.000000001", 1, 1),
            (b"1.0000000019", 1, 1),
            (b"-1", -1, 0),
            (b"-0.25", -1, 750_000_000),
            (b"-1.5", -2, 500_000_000),
        ] {
            let shown = String::from_utf8_lossy(value);
            assert_eq!(time(value), Time::new(seconds, nanos), "{shown}");
            assert!(time(value).is_some(), "{shown}");
        }
        for none in [
            &b""[..],
            b".5",
            b"-",
            b"--1",
            b"+1",
            b"1.5.5",
            b"1.x",
            b"1e3",
            b"9223372036854775808",
        ] {
            assert_eq!(time(none), None, "{}", String::from_utf8_lossy(none));
        }
    }
}
