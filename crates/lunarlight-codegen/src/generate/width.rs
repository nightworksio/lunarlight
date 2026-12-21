//! How wide a whole number is, as its `format` says.

/// The type a whole number is held in where a language has one for each
/// width, as Rust does.
///
/// A `format` names a width by its bits, `int32` or `uint8`, and `uint` and
/// `int` alone are a machine's own, held in 64 bits so that no machine reads
/// less than another. A number whose `format` says nothing of a width, or
/// one wider than 64 bits, which serde reads inside no tagged union, is held
/// in 64 bits with a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Width(&'static str);

impl Width {
    /// The width of a number of `format`.
    pub(super) fn of(format: Option<&str>) -> Self {
        Self(match format {
            Some("int8") => "i8",
            Some("int16") => "i16",
            Some("int32") => "i32",
            Some("uint8") => "u8",
            Some("uint16") => "u16",
            Some("uint32") => "u32",
            Some("uint" | "uint64") => "u64",
            _ => "i64",
        })
    }

    /// The Rust type of it.
    pub(super) const fn rust(self) -> &'static str {
        self.0
    }
}
