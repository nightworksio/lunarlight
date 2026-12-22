//! The keys of PHP's arrays, as the bytes PHP writes them as.

use ext_php_rs::types::ArrayKey;

/// The bytes of an array's key, as PHP's `(string)` writes it. A key of
/// PHP's own holds bytes, which may be no text; any other is written as
/// it reads.
pub(crate) fn key_bytes(key: &ArrayKey<'_>) -> Vec<u8> {
    match key {
        ArrayKey::ZendString(text) => text.as_bytes().to_vec(),
        other => other.to_string().into_bytes(),
    }
}
