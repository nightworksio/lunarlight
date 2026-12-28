//! What a file of the store holds: the write stamp of the write that made
//! it, on a line of its own, then the value as it was given.

use lunarlight_rand::Random;
use lunarlight_store::{Stamped, StoreError, Versionstamp};

/// How many random bytes a stamp is drawn from: enough that no two writes,
/// of any number, draw the same.
const DRAWN: usize = 16;

/// How many bytes a stamp is written in: two hexadecimal digits for each it
/// was drawn from.
pub(crate) const STAMP: usize = DRAWN * 2;

/// A stamp no earlier write drew, written in lower-case hexadecimal.
///
/// # Errors
///
/// Where the host has no randomness to give, which may pass.
pub(crate) fn drawn(random: &impl Random) -> Result<String, StoreError> {
    let bytes = random.bytes(DRAWN).map_err(StoreError::unavailable)?;
    Ok(lunarlight_encoding::encode_hex(&bytes))
}

/// The file that holds `value`, written with `stamp`.
pub(crate) fn written(stamp: &str, value: &[u8]) -> Vec<u8> {
    [stamp.as_bytes(), b"\n", value].concat()
}

/// What stands at a key's path is not a file this store wrote.
pub(crate) fn foreign() -> StoreError {
    StoreError::foreign("a file at a key's path holds no write stamp: the store did not write it")
}

/// What stands at a key's path is longer than is read. The store writes no
/// such file, so it is another's, or was written where more is read.
pub(crate) fn too_long() -> StoreError {
    StoreError::foreign(
        "a file at a key's path is longer than an answer is read within: the store did not write \
         it, or wrote it where the API's limits read more",
    )
}

/// The value the file `content` holds, and its stamp.
///
/// # Errors
///
/// As [`foreign`] where the file is not one this store wrote: what another
/// wrote at a key's path is refused, not taken for a value.
pub(crate) fn read(mut content: Vec<u8>) -> Result<Stamped, StoreError> {
    let stamped = content.get(..=STAMP).is_some_and(|head| {
        let (stamp, line) = head.split_at(STAMP);
        line == b"\n"
            && stamp
                .iter()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    if !stamped {
        return Err(foreign());
    }
    let value = content.split_off(STAMP.saturating_add(1));
    content.truncate(STAMP);
    let stamp = String::from_utf8(content).map_err(StoreError::refused)?;
    Ok(Stamped {
        value,
        versionstamp: Versionstamp(stamp),
    })
}

#[cfg(test)]
mod tests;
