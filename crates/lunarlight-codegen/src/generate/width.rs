//! How wide a whole number is, as its `format` says.

/// Each `format` that names how wide a whole number is, with the Rust type
/// a number of it is held in.
///
/// A `format` names a width by its bits, `int32` or `uint8`, and `uint` and
/// `int` alone are a machine's own, held in 64 bits so that no machine reads
/// less than another. It is the one list of them: a generator reads a width
/// from it, and whoever holds a schema to the formats a client is written
/// from reads the names from it.
pub const WIDTHS: [(&str, &str); 10] = [
    ("int8", "i8"),
    ("int16", "i16"),
    ("int32", "i32"),
    ("int64", "i64"),
    ("int", "i64"),
    ("uint8", "u8"),
    ("uint16", "u16"),
    ("uint32", "u32"),
    ("uint64", "u64"),
    ("uint", "u64"),
];

/// The Rust type of a whole number whose `format` names none of [`WIDTHS`].
const WIDEST: &str = "i64";

/// The type a whole number is held in where a language has one for each
/// width, as Rust does.
///
/// A number whose `format` says nothing of a width, or names one wider than
/// 64 bits, which serde reads inside no tagged union, is held in 64 bits
/// with a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Width(&'static str);

impl Width {
    /// The width of a number of `format`.
    pub(super) fn of(format: Option<&str>) -> Self {
        Self(
            WIDTHS
                .iter()
                .find(|(named, _)| Some(*named) == format)
                .map_or(WIDEST, |(_, held)| *held),
        )
    }

    /// Whether `value` is a number of it that every language writes: PHP
    /// reads the digits of the least one of 64 bits as a number too great,
    /// and then its sign, and has none past the most of them.
    pub(super) fn holds(self, value: i64) -> bool {
        match self.0 {
            "i8" => i8::try_from(value).is_ok(),
            "i16" => i16::try_from(value).is_ok(),
            "i32" => i32::try_from(value).is_ok(),
            "u8" => u8::try_from(value).is_ok(),
            "u16" => u16::try_from(value).is_ok(),
            "u32" => u32::try_from(value).is_ok(),
            "u64" => value >= 0,
            _ => value != i64::MIN,
        }
    }

    /// The Rust type of it.
    pub(super) const fn rust(self) -> &'static str {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_holds_what_is_between_its_ends_and_every_language_writes() {
        for (format, least, most) in [
            ("int8", -128, 127),
            ("int16", -32_768, 32_767),
            ("int32", -2_147_483_648, 2_147_483_647),
            ("int64", -i64::MAX, i64::MAX),
            ("int", -i64::MAX, i64::MAX),
            ("uint8", 0, 255),
            ("uint16", 0, 65_535),
            ("uint32", 0, 4_294_967_295),
            ("uint64", 0, i64::MAX),
            ("uint", 0, i64::MAX),
        ] {
            let width = Width::of(Some(format));
            assert!(width.holds(least) && width.holds(most), "{format}");
            for past in [i64::checked_sub(least, 1), i64::checked_add(most, 1)] {
                assert!(!past.is_some_and(|past| width.holds(past)), "{format}");
            }
        }
    }
}
