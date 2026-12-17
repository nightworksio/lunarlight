//! Whether a text is the name of a secret, and plainly no secret itself, as
//! the crate's `reference` module says.

/// The longest name of a secret that is left as a reference, in bytes, as
/// [`is_reference`] holds it.
pub const REFERENCE_MOST_BYTES: usize = lunarlight_redact::reference::MOST_BYTES;

/// The longest word of the name of a secret that is left as a reference, in
/// bytes, as [`is_reference`] holds it.
pub const REFERENCE_MOST_WORD_BYTES: usize = lunarlight_redact::reference::MOST_WORD_BYTES;

/// Whether `name` is plainly the name of a secret and no secret, one a
/// redactor leaves as a reference: words of capitals, each with digits after
/// it or none, or of digits alone, joined by `_`, beginning with a capital,
/// as `lunarlight_redact::reference::is_reference` says. A host holds the
/// names it writes to this, so that none is a value a redactor would take.
/// Bytes that are not UTF-8 are none.
#[must_use]
pub fn is_reference(name: &[u8]) -> bool {
    lunarlight_redact::reference::is_reference(name)
}
