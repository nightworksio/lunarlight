//! A request's head, read from the texts Fetch hands over.

use std::net::IpAddr;

use http::request::Parts;
use lunarlight_moth::handover::{HandoverError, Received, Target, TrustedHeaders};

/// The head of the request whose method, URL and headers Fetch handed over,
/// each as JavaScript's text, sent from `client` where the runtime said
/// where from, and from the client a header `trusted` names says.
///
/// Fetch hands over what it has read already, so none of what
/// [`HandoverError`] names is met; each is answered `400` all the same, rather
/// than left to a conversion that cannot fail. The URL has the scheme the
/// client used, so no header is asked for one.
///
/// # Errors
///
/// [`HandoverError`], for the request to be answered `400`.
pub fn head(
    method: String,
    url: String,
    headers: impl IntoIterator<Item = (String, String)>,
    trusted: &TrustedHeaders,
    client: Option<IpAddr>,
) -> Result<Parts, HandoverError> {
    let received = Received::of(method, Target::Url(url));
    let received = match client {
        Some(client) => received.client_at(client),
        None => received,
    };
    headers
        .into_iter()
        .fold(received, |received, (name, value)| {
            received.text(name, &value)
        })
        .head(trusted)
}

/// `written` as the address of a client, with or without the brackets a URL
/// writes one of IPv6 in, as runtimes name who connected.
#[must_use]
pub fn address(written: &str) -> Option<IpAddr> {
    let written = written
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(written);
    written.parse().ok()
}

#[cfg(test)]
mod tests;
