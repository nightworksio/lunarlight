//! The media types and the names `ActivityPub`'s documents are served and
//! written with.

use lunarlight_http::{MediaReading, MediaType};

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
/// Activity Streams context among its URIs. The type is read as http reads
/// a media type as `reading` says, in any case, and a field that is none is
/// no document.
///
/// A server answers a page meant for a browser at the same URL, and a page
/// read as a document would be read as whatever it happens to say.
#[must_use]
pub fn is_activity_json(content_type: Option<&str>, reading: MediaReading) -> bool {
    let Some(media) = content_type.and_then(|text| MediaType::read(text, reading)) else {
        return false;
    };
    match media.essence() {
        ACTIVITY_JSON => true,
        "application/ld+json" => media
            .parameter("profile")
            .is_some_and(|profile| profile.split(' ').any(|named| named == STREAMS)),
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
            "application/ld+json; Profile=\"https://www.w3.org/ns/activitystreams\"",
        ] {
            assert!(
                is_activity_json(Some(served), MediaReading::Strict),
                "{served}"
            );
        }
        for served in [
            "application/json",
            "text/plain",
            "application/ld+json",
            "application/ld+json; profile=\"https://example.org/other\"",
            "text/html; profile=\"https://www.w3.org/ns/activitystreams\"",
            "application/activity+json; charset",
            "",
        ] {
            assert!(
                !is_activity_json(Some(served), MediaReading::Strict),
                "{served}"
            );
        }
        assert!(!is_activity_json(None, MediaReading::Lenient));
        let unquoted = "application/ld+json; profile=https://www.w3.org/ns/activitystreams";
        assert!(!is_activity_json(Some(unquoted), MediaReading::Strict));
        assert!(is_activity_json(Some(unquoted), MediaReading::Lenient));
    }
}
