//! How much of a request's body is read before the application is handed
//! the request.

use std::io::{self, ErrorKind, Read};

use http::HeaderMap;
use lunarlight_moth::Taken;

/// The most of a body read at once, onto the stack, before it is kept.
const PART: usize = 8192;

/// The body of a request with `headers`, read from `body` as far as the
/// application reads one, as `lunarlight_moth::Taken` reads it: all of it
/// where `most` is `None`, none where its `Content-Length` announces more
/// than `most` bytes, and otherwise at most one byte past `most`.
///
/// The application refuses a body longer than its limit, or one announced
/// so, as `413` before it routes the request, so a byte past the limit is
/// all it needs to see of a body that is too long, and a body announced so
/// need not be read at all. The announcement is read as the application
/// reads it, so the two cannot disagree on it.
///
/// # Errors
///
/// Where `body` broke off before its end, or before the byte past `most`.
pub(crate) fn read(
    body: &mut dyn Read,
    headers: &HeaderMap,
    most: Option<usize>,
) -> io::Result<Vec<u8>> {
    let mut taken = Taken::new(most, headers);
    let mut part = [0_u8; PART];
    while let Some(wanted) = taken.wanted() {
        // A read is held to what is wanted, so no byte past it is asked of
        // the client.
        let wanted = u64::try_from(wanted).unwrap_or(u64::MAX);
        let size = match Read::take(&mut *body, wanted).read(&mut part) {
            Ok(0) => break,
            Ok(size) => size,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        taken.took(part.get(..size).unwrap_or_default());
    }
    Ok(taken.into_body())
}

#[cfg(test)]
mod tests;
