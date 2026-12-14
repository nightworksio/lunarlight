//! The `proxy/` cases: the client a request came from, as the proxies a
//! caller trusts name it, and a message's headers without those of one
//! connection, as the head of `vectors.rs` describes them.

use lunarlight_http::Headers;
use lunarlight_http::proxy::{self, Forwarding};
use lunarlight_ip::Range;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `proxy/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    let headers = Headers::received(input.headers.clone().expect("the vector names headers"));
    if case.starts_with("proxy/end-to-end/") {
        let kept = proxy::end_to_end(&headers);
        let kept: Vec<Json> = kept
            .iter()
            .map(|(name, value)| json!([name, *value.expose()]))
            .collect();
        return json!({ "ok": kept });
    }
    assert!(
        case.starts_with("proxy/client/"),
        "{case} is no kind of case this runner knows"
    );
    let peer = input.peer.as_deref().expect("the vector names a peer");
    let peer = peer.parse().expect("a peer is an address");
    let forwarding = match input.field.as_deref().expect("the vector names a field") {
        "Forwarded" => Forwarding::Forwarded,
        "X-Forwarded-For" => Forwarding::XForwardedFor,
        other => panic!("{other} is no field a proxy names a client in"),
    };
    let trusted: Vec<Range> = input
        .trusted
        .as_deref()
        .expect("the vector names the trusted ranges")
        .iter()
        .map(|range| Range::read(range).expect("a trusted range reads"))
        .collect();
    let client = proxy::client(peer, &headers, forwarding, &trusted);
    json!({ "ok": {
        "address": client.address().to_string(),
        "proto": client.proto(),
        "host": client.host(),
    } })
}
