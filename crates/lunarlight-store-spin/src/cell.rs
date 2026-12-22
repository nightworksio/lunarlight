//! What the row under the name of a key holds, and where its value is.
//!
//! That row is the key's cell. It is eight bytes whenever it is there, because
//! Spin's built-in store stops at a count of any other length, and a cell is made
//! by the host's count. A value is of any length, so it is in a row of its own,
//! and the cell holds the versionstamp that names that row.

use lunarlight_store::{StoreError, Versionstamp};

/// A versionstamp as it was drawn, and as a cell holds it.
pub(crate) type Stamp = [u8; 8];

/// The cell of a key without a value: one that was deleted, or one whose cell was
/// made and not yet written. It is the host's count of nothing.
pub(crate) const EMPTY: Stamp = [0; 8];

/// The versionstamp of the value a cell names, or `None` where the key has none.
///
/// A row of another length was written by something else, and the host would stop
/// at it if it were asked to count there, so it is refused before anything is
/// asked.
pub(crate) fn read(cell: &[u8]) -> Result<Option<Stamp>, StoreError> {
    let stamp = Stamp::try_from(cell).map_err(|_| {
        StoreError::refused("the row of a key there was not written through this store")
    })?;
    Ok((stamp != EMPTY).then_some(stamp))
}

/// The versionstamp that was drawn as `stamp`.
pub(crate) fn versionstamp(stamp: Stamp) -> Versionstamp {
    Versionstamp(lunarlight_encoding::encode_hex(&stamp))
}

/// The name of the row that holds the value at `stamp` of the key whose cell is
/// `name`.
///
/// The name of a key ends with `~` and has no `=`, so this is the name of no key,
/// and no cell is ever at it.
pub(crate) fn value(name: &str, stamp: Stamp) -> String {
    format!("{name}={}", versionstamp(stamp).0)
}

#[cfg(test)]
mod tests {
    use lunarlight_store::FailedKind;

    use super::*;

    const DRAWN: Stamp = [0x00, 0x01, 0x02, 0x03, 0x0a, 0x0b, 0x0e, 0xff];

    #[test]
    fn a_cell_names_the_value_by_its_versionstamp() {
        assert_eq!(read(&DRAWN), Ok(Some(DRAWN)));
        assert_eq!(versionstamp(DRAWN).0, "000102030a0b0eff");
        assert_eq!(value("a~b~", DRAWN), "a~b~=000102030a0b0eff");
    }

    #[test]
    fn the_count_of_nothing_is_a_key_without_a_value() {
        assert_eq!(read(&[0; 8]), Ok(None));
        assert_eq!(
            read(&[0, 0, 0, 0, 0, 0, 0, 1]),
            Ok(Some([0, 0, 0, 0, 0, 0, 0, 1]))
        );
    }

    #[test]
    fn a_row_of_another_length_is_refused() {
        for row in [&b""[..], b"0", &[0; 7], &[0; 9], b"a value of another"] {
            let refused = read(row).unwrap_err();
            assert_eq!(refused.failed(), FailedKind::Refused, "{row:?}");
        }
    }
}
