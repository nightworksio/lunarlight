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

    /// The Rust type of it.
    pub(super) const fn rust(self) -> &'static str {
        self.0
    }
}
