//! What a row holds: a value or the mark of a deleted key, and its versionstamp.

use lunarlight_store::{Stamped, StoreError, Versionstamp};

/// How many bytes a versionstamp is drawn as.
pub(crate) const STAMP: usize = 16;

/// What a row that holds a value starts with.
const VALUE: u8 = b'v';

/// What the row of a deleted key starts with.
const DELETED: u8 = b'd';

/// The versionstamp that was drawn as `stamp`.
pub(crate) fn versionstamp(stamp: &[u8]) -> Versionstamp {
    Versionstamp(base16ct::lower::encode_string(stamp))
}

/// The row of `value` at the versionstamp drawn as `stamp`.
pub(crate) fn value(stamp: &[u8], value: &[u8]) -> Vec<u8> {
    [&[VALUE], stamp, value].concat()
}

/// The row of a deleted key.
///
/// It carries a stamp of its own, as a value does, so no two rows a key ever has
/// are the same bytes: a host that compares a row with what was read then never
/// takes a later one for it.
pub(crate) fn deleted(stamp: &[u8]) -> Vec<u8> {
    [&[DELETED], stamp].concat()
}

/// The value in `row` and its versionstamp, or `None` where the key was deleted.
///
/// A row of another shape was written by something else, which would change it
/// and give it no new versionstamp, so it is refused and not guessed at.
pub(crate) fn read(row: &[u8]) -> Result<Option<Stamped>, StoreError> {
    let parts = row.split_first();
    let parts = parts.and_then(|(kind, rest)| Some((*kind, rest.split_at_checked(STAMP)?)));
    match parts {
        Some((VALUE, (stamp, value))) => Ok(Some(Stamped {
            value: value.to_vec(),
            versionstamp: versionstamp(stamp),
        })),
        Some((DELETED, (_, []))) => Ok(None),
        _ => Err(StoreError::refused(
            "a row there was not written through this store",
        )),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::Failed;

    use super::*;

    const DRAWN: [u8; STAMP] = [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0xff,
    ];

    #[test]
    fn a_value_is_kept_behind_its_versionstamp() {
        let row = value(&DRAWN, b"one");
        assert_eq!(row.len(), 1 + STAMP + 3);
        assert_eq!(row[0], b'v');
        assert_eq!(row[1..=STAMP], DRAWN);
        let read = read(&row).unwrap().unwrap();
        assert_eq!(read.value, b"one");
        assert_eq!(read.versionstamp.0, "000102030405060708090a0b0c0d0eff");
        assert_eq!(read.versionstamp, versionstamp(&DRAWN));
    }

    #[test]
    fn a_value_may_be_empty() {
        let read = read(&value(&DRAWN, b"")).unwrap().unwrap();
        assert_eq!(read.value, b"");
    }

    #[test]
    fn a_deleted_key_has_no_value_and_a_stamp_of_its_own() {
        let row = deleted(&DRAWN);
        assert_eq!(row.len(), 1 + STAMP);
        assert_eq!(row[0], b'd');
        assert_eq!(row[1..], DRAWN);
        assert_eq!(read(&row), Ok(None));
    }

    #[test]
    fn a_row_of_another_shape_is_refused() {
        let short = &value(&DRAWN, b"")[..STAMP];
        let long = [deleted(&DRAWN), b"more".to_vec()].concat();
        let other = [b"x".to_vec(), DRAWN.to_vec()].concat();
        for row in [b"", b"v", short, &long, &other, b"1"] as [&[u8]; 6] {
            let refused = read(row).unwrap_err();
            assert_eq!(refused.failed(), Failed::Refused, "{row:?}");
        }
    }
}
