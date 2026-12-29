//! The header Spin names a request's client in, which it writes itself.

use http::HeaderName;
use lunarlight_moth::handover::TrustedHeaders;

/// The field Spin names a request's client in, its address and its port.
/// Spin replaces a header of that name a client sends, so a client cannot
/// name itself another. It is the address that connected to Spin, so
/// behind a proxy it is the proxy's.
const CLIENT_ADDR: HeaderName = HeaderName::from_static("spin-client-addr");

/// The headers whose word is taken: Spin's own on the client. The scheme is
/// `wasi:http`'s to say, beside the request.
pub(crate) fn trusted() -> TrustedHeaders {
    TrustedHeaders::none().client(CLIENT_ADDR)
}

#[cfg(test)]
mod tests {
    use lunarlight_moth::Peer;
    use lunarlight_moth::handover::{Received, Target};

    use super::*;

    #[test]
    fn the_client_spin_names_is_put_beside_the_request_and_no_other() {
        let subject = |name: &str| {
            let target = Target::Parts {
                scheme: Some("https".to_owned()),
                authority: Some("notes.example".to_owned()),
                path_and_query: None,
            };
            let received = Received::of("GET", target).field(name, b"192.0.2.7:52341");
            Peer::subject_of(&received.head(&trusted()).unwrap())
        };
        assert_eq!(subject("spin-client-addr").as_deref(), Some("192.0.2.7"));
        assert_eq!(subject("x-forwarded-for"), None);
    }
}
