//! What a request's method is told as, where it is counted or searched for.

use http::Method;

/// The methods HTTP's semantic conventions name.
const KNOWN: [Method; 9] = [
    Method::CONNECT,
    Method::DELETE,
    Method::GET,
    Method::HEAD,
    Method::OPTIONS,
    Method::PATCH,
    Method::POST,
    Method::PUT,
    Method::TRACE,
];

/// The name `method` is told under as OpenTelemetry's `http.request.method`:
/// its own where the conventions name it, and `_OTHER` where they do not,
/// so that a client cannot fill a log or a meter with names of its own.
///
/// ```
/// use http::Method;
/// use lunarlight_moth::method_name;
///
/// assert_eq!(method_name(&Method::GET), "GET");
/// assert_eq!(method_name(&Method::from_bytes(b"BREW")?), "_OTHER");
/// # Ok::<(), http::method::InvalidMethod>(())
/// ```
#[must_use]
pub fn method_name(method: &Method) -> &str {
    if KNOWN.contains(method) {
        method.as_str()
    } else {
        "_OTHER"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_method_the_conventions_name_is_itself_and_any_other_is_told_alike() {
        for method in &KNOWN {
            assert_eq!(method_name(method), method.as_str());
        }
        let brew = Method::from_bytes(b"BREW").unwrap();
        assert_eq!(method_name(&brew), "_OTHER");
    }
}
