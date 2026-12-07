//! The media types and the names `ActivityPub`'s documents are served and
//! written with.

/// The media type an activity is sent as and a document is served and
/// asked for as.
pub const ACTIVITY_JSON: &str = "application/activity+json";

/// The other media type a document is served as: JSON-LD under the
/// Activity Streams profile.
pub const LD_JSON: &str = "application/ld+json; profile=\"https://www.w3.org/ns/activitystreams\"";

/// The media type a `WebFinger` answer is served as (RFC 7033).
pub const JRD_JSON: &str = "application/jrd+json";

/// The Activity Streams context, which a document names as its
/// `@context`, alone or among others.
pub const STREAMS: &str = "https://www.w3.org/ns/activitystreams";

/// The same context written over plain HTTP, which some servers write and
/// every JSON-LD reader takes as the same.
pub const STREAMS_HTTP: &str = "http://www.w3.org/ns/activitystreams";

/// Everyone, as an activity addresses them.
pub const PUBLIC: &str = "https://www.w3.org/ns/activitystreams#Public";

/// Whether a document answered with the `Content-Type` `content_type` is
/// an `ActivityPub` document: `application/activity+json` with any
/// parameters, or `application/ld+json` with a `profile` that names the
/// Activity Streams context among its URIs. The type is read in any case.
///
/// A server answers a page meant for a browser at the same URL, and a page
/// read as a document would be read as whatever it happens to say.
#[must_use]
pub fn is_activity_json(content_type: Option<&str>) -> bool {
    let Some((kind, parameters)) =
        content_type.map(|value| value.split_once(';').unwrap_or((value, "")))
    else {
        return false;
    };
    match kind.trim().to_ascii_lowercase().as_str() {
        ACTIVITY_JSON => true,
        "application/ld+json" => parameters.split(';').any(|parameter| {
            parameter
                .trim()
                .strip_prefix("profile=")
                .is_some_and(|profile| {
                    profile
                        .trim_matches('"')
                        .split(' ')
                        .any(|named| named == STREAMS)
                })
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_activitypub_json_by_its_content_type() {
        for served in [
            "application/activity+json",
            "application/activity+json; charset=utf-8",
            "Application/Activity+JSON",
            LD_JSON,
            "application/ld+json;profile=\"https://www.w3.org/ns/activitystreams https://w3id.org/security/v1\"",
            "application/ld+json; charset=utf-8; profile=\"https://www.w3.org/ns/activitystreams\"",
        ] {
            assert!(is_activity_json(Some(served)), "{served}");
        }
        for served in [
            "application/json",
            "text/plain",
            "application/ld+json",
            "application/ld+json; profile=\"https://example.org/other\"",
            "text/html; profile=\"https://www.w3.org/ns/activitystreams\"",
            "",
        ] {
            assert!(!is_activity_json(Some(served)), "{served}");
        }
        assert!(!is_activity_json(None));
    }
}
