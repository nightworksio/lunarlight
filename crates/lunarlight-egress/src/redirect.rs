//! Where a redirect leads, and what may be taken there.

use lunarlight_http::base::{LED, led};
use lunarlight_http::{Headers, Method, Request, Response};
use lunarlight_secret::{Carried, Segment};

use crate::destination::Destination;

/// The headers taken to another origin.
///
/// A list of what may go, because what must not cannot be listed: a service
/// authenticates by `X-Api-Key` as readily as by `Authorization`. The trace
/// a request is a part of goes along, so the service it is led to carries
/// the same trace on: W3C Trace Context's `traceparent` and `tracestate`
/// hold ids and what each service kept of its own, written to be passed on.
/// Their names are written here rather than taken from `trace`, which a
/// policy would otherwise carry for two words.
const TAKEN: &[&str] = &[
    "accept",
    "accept-language",
    "user-agent",
    "traceparent",
    "tracestate",
];

/// The request `response` redirects `request` to, or nothing where the
/// response is the answer.
///
/// Only a `GET` or a `HEAD` without a body is followed, and stays what it
/// was. Anything else may already have been acted on, and what it carries
/// was meant for the host it was sent to. Nothing is followed from HTTPS to
/// anything less.
pub(crate) fn next(request: &Request, response: &Response) -> Option<Request> {
    let moved = matches!(response.status, 301 | 302 | 303 | 307 | 308);
    let reads = matches!(request.method, Method::Get | Method::Head);
    if !moved || !reads || !request.body.is_empty() {
        return None;
    }
    let from = Destination::of(&request.url).ok()?;
    let to = from.onward(&response.headers.get("location")?.expose())?;
    if from.secure() && to.scheme() != "https" {
        return None;
    }
    let same = from.same_origin(&to);
    let headers = if same {
        request.headers.clone()
    } else {
        taken(&request.headers)
    };
    Some(Request {
        // Shown by its origin, since a service signs what it redirects to.
        url: led(to.expose_href(), LED),
        headers,
        carries: bound(request, same),
        // Checked for the host before this one, and no use for the next.
        addresses: None,
        ..request.clone()
    })
}

/// The bound secrets the request `request` is led to is held to, though it
/// holds none of them itself: those of the URL it is led from, and those
/// of the headers left behind where it is led to another origin, beside
/// what `request` was held to already.
///
/// A service that was sent a secret can write it into where it leads, and
/// lead there by way of a host the secret may go to. So what a request
/// began with holds every request it is led to, by name and hosts alone:
/// the values stay where they were.
fn bound(request: &Request, same: bool) -> Vec<Carried> {
    let headers = request.headers.iter().filter(|_| !same);
    let left = headers.flat_map(|(_, value)| value.carried());
    let held = request.carries.iter().cloned();
    held.chain(request.url.carried()).chain(left).collect()
}

/// The headers another origin may be sent: those on the list that hold no
/// secret.
fn taken(headers: &Headers) -> Headers {
    let mut taken = Headers::new();
    for (name, value) in headers {
        let plain = |segment: &Segment| matches!(segment, Segment::Plain(_));
        let listed = TAKEN.iter().any(|taken| taken.eq_ignore_ascii_case(name));
        if listed && value.segments().iter().all(plain) {
            taken.add(name.as_str(), value.clone());
        }
    }
    taken
}

#[cfg(test)]
mod tests;
