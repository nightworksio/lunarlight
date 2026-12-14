//! How much of a request's body is read before the application is handed
//! the request.

use std::io::{self, Read};

use http::HeaderMap;
use http::header::CONTENT_LENGTH;

/// The body of a request with `headers`, read from `body` as far as the
/// application reads one: all of it where `most` is `None`, none where its
/// `Content-Length` announces more than `most` bytes, and otherwise at most
/// one byte past `most`.
///
/// The application refuses a body longer than its limit, or one announced
/// so, as `413` before it routes the request, so a byte past the limit is
/// all it needs to see of a body that is too long, and a body announced so
/// need not be read at all. The announcement is read as the application
/// reads it: a decimal number of bytes; one it cannot read announces
/// nothing, and the body is measured as it is read.
///
/// # Errors
///
/// Where `body` broke off before its end, or before the byte past `most`.
pub(crate) fn read(
    mut body: impl Read,
    headers: &HeaderMap,
    most: Option<usize>,
) -> io::Result<Vec<u8>> {
    let mut read = Vec::new();
    let Some(most) = most else {
        body.read_to_end(&mut read)?;
        return Ok(read);
    };
    // A limit that does not fit in a `u64` is one no announcement passes,
    // and no body is longer than `u64::MAX` bytes, so the byte past it is
    // never asked for.
    let most = u64::try_from(most).unwrap_or(u64::MAX);
    let announced = headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.parse::<u64>().ok());
    if announced.is_some_and(|announced| announced > most) {
        return Ok(read);
    }
    body.take(most.saturating_add(1)).read_to_end(&mut read)?;
    Ok(read)
}

#[cfg(test)]
mod tests;
