//! A response as the application answered it, made what Spin is handed.

use std::fmt;

use http::header::CONTENT_LENGTH;
use lunarlight_moth::Response;

/// A response as `wasi:http` takes one: its status, its fields in order,
/// and its body whole.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Sent {
    /// Its status code.
    pub(crate) status: u16,
    /// Each field's name and value.
    pub(crate) fields: Vec<(String, Vec<u8>)>,
    /// Its body.
    pub(crate) body: Vec<u8>,
}

/// The status, the names of the fields and the body's length: a value or
/// the body may carry a token the application hands out.
impl fmt::Debug for Sent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.fields.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Sent")
            .field("status", &self.status)
            .field("fields", &names)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .finish()
    }
}

impl Sent {
    /// `response`, the answer to a request that was a `HEAD` where `head`
    /// says so.
    ///
    /// The host holds a body to the length a `Content-Length` announces,
    /// and fails one that is shorter. The application answers a `HEAD`
    /// with the fields of its `GET` and no body, so a length its `GET`
    /// announced is left out of the answer to a `HEAD`, which is sent
    /// whole and with no body all the same.
    pub(crate) fn of(response: Response, head: bool) -> Self {
        let (parts, body) = response.into_parts();
        let fields = parts
            .headers
            .iter()
            .filter(|(name, _)| !(head && **name == CONTENT_LENGTH))
            .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
            .collect();
        Self {
            status: parts.status.as_u16(),
            fields,
            body,
        }
    }

    /// A response of `status` alone, with no field and no body: what a
    /// component answers where its application could not.
    pub(crate) const fn status(status: u16) -> Self {
        Self {
            status,
            fields: Vec::new(),
            body: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
