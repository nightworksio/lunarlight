//! The tags this crate knows: the form of each one's value, which kind of
//! playlist it belongs to, whether it may appear more than once, and which
//! of its attributes are addresses.
//!
//! The names are matched exactly, as RFC 8216 §4.1 says tags are: case
//! sensitive. A line that would be a known tag in another case is a comment
//! to the player as much as to this reader, and is reported as skipped for
//! it, so a caller that must refuse what some lenient reader might fetch
//! can.
//!
//! An attribute is an address because its tag's section says so, and for
//! no other reason: not because its name ends in `URI`, and not because its
//! value looks like one. The sections are RFC 8216's and its second
//! edition's (`draft-pantos-hls-rfc8216bis`), with the interstitial and
//! preloading classes of `EXT-X-DATERANGE` from that draft's appendices D
//! and F.

/// The form of a tag's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// No value, and no `:`.
    Bare,
    /// A decimal integer.
    Integer,
    /// An enumerated string.
    Enumerated,
    /// `EXTINF`: a duration, a comma, and a title that may be empty.
    Inf,
    /// `EXT-X-BYTERANGE`: a length, and `@` and an offset if it has one.
    ByteRange,
    /// Text that is not empty, such as a date and time.
    Text,
    /// An attribute list.
    Attributes,
}

/// Which kind of playlist a tag belongs to (RFC 8216 §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// Either kind: the basic tags and those of §4.3.5 (§4.4.2 of the
    /// second edition).
    Either,
    /// A media playlist: its own tags, its segments' and its metadata's.
    Media,
    /// A multivariant playlist.
    Multivariant,
}

/// What this crate knows of one tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Known {
    pub(crate) name: &'static str,
    pub(crate) form: Form,
    pub(crate) group: Group,
    /// Whether a playlist may hold it once at most.
    pub(crate) once: bool,
    /// The attributes that are addresses, whatever the tag's other
    /// attributes say.
    pub(crate) addresses: &'static [&'static str],
}

const fn tag(name: &'static str, form: Form, group: Group, once: bool) -> Known {
    Known {
        name,
        form,
        group,
        once,
        addresses: &[],
    }
}

const fn addressing(name: &'static str, group: Group, addresses: &'static [&'static str]) -> Known {
    Known {
        name,
        form: Form::Attributes,
        group,
        once: false,
        addresses,
    }
}

/// The one attribute most tags name an address with.
const URI: &[&str] = &["URI"];

/// Every tag known, in the order of the second edition's sections.
pub(crate) const KNOWN: &[Known] = &[
    tag("EXTM3U", Form::Bare, Group::Either, true),
    tag("EXT-X-VERSION", Form::Integer, Group::Either, true),
    tag(
        "EXT-X-INDEPENDENT-SEGMENTS",
        Form::Bare,
        Group::Either,
        true,
    ),
    tag("EXT-X-START", Form::Attributes, Group::Either, true),
    tag("EXT-X-DEFINE", Form::Attributes, Group::Either, false),
    tag("EXT-X-TARGETDURATION", Form::Integer, Group::Media, true),
    tag("EXT-X-MEDIA-SEQUENCE", Form::Integer, Group::Media, true),
    tag(
        "EXT-X-DISCONTINUITY-SEQUENCE",
        Form::Integer,
        Group::Media,
        true,
    ),
    tag("EXT-X-ENDLIST", Form::Bare, Group::Media, true),
    tag("EXT-X-PLAYLIST-TYPE", Form::Enumerated, Group::Media, true),
    tag("EXT-X-I-FRAMES-ONLY", Form::Bare, Group::Media, true),
    tag("EXT-X-PART-INF", Form::Attributes, Group::Media, true),
    tag("EXT-X-SERVER-CONTROL", Form::Attributes, Group::Media, true),
    tag("EXTINF", Form::Inf, Group::Media, false),
    tag("EXT-X-BYTERANGE", Form::ByteRange, Group::Media, false),
    tag("EXT-X-DISCONTINUITY", Form::Bare, Group::Media, false),
    addressing("EXT-X-KEY", Group::Media, URI),
    addressing("EXT-X-MAP", Group::Media, URI),
    tag("EXT-X-PROGRAM-DATE-TIME", Form::Text, Group::Media, false),
    tag("EXT-X-GAP", Form::Bare, Group::Media, false),
    tag("EXT-X-BITRATE", Form::Integer, Group::Media, false),
    addressing("EXT-X-PART", Group::Media, URI),
    // Its addresses depend on its class; see `addresses`.
    tag("EXT-X-DATERANGE", Form::Attributes, Group::Media, false),
    tag("EXT-X-SKIP", Form::Attributes, Group::Media, false),
    addressing("EXT-X-PRELOAD-HINT", Group::Media, URI),
    addressing("EXT-X-RENDITION-REPORT", Group::Media, URI),
    addressing("EXT-X-MEDIA", Group::Multivariant, URI),
    tag(
        "EXT-X-STREAM-INF",
        Form::Attributes,
        Group::Multivariant,
        false,
    ),
    addressing("EXT-X-I-FRAME-STREAM-INF", Group::Multivariant, URI),
    addressing("EXT-X-SESSION-DATA", Group::Multivariant, URI),
    addressing("EXT-X-SESSION-KEY", Group::Multivariant, URI),
    Known {
        once: true,
        ..addressing(
            "EXT-X-CONTENT-STEERING",
            Group::Multivariant,
            &["SERVER-URI"],
        )
    },
];

/// What is known of the tag `name`, matched exactly.
pub(crate) fn known(name: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|known| known.name == name)
}

/// The class an interstitial's `EXT-X-DATERANGE` has (appendix D.2).
pub(crate) const INTERSTITIAL: &str = "com.apple.hls.interstitial";

/// The class a preloading `EXT-X-DATERANGE` has (appendix F).
pub(crate) const PRELOAD: &str = "com.apple.hls.preload";

/// The attributes of `known` that are addresses, where its quoted `CLASS`
/// is `class`. Only `EXT-X-DATERANGE` has a class: its client attributes
/// mean what their class says, and an address in one class is text in any
/// other.
pub(crate) fn addresses(known: &Known, class: Option<&str>) -> &'static [&'static str] {
    match (known.name, class) {
        ("EXT-X-DATERANGE", Some(INTERSTITIAL)) => &["X-ASSET-URI", "X-ASSET-LIST"],
        ("EXT-X-DATERANGE", Some(PRELOAD)) => &["X-URI"],
        _ => known.addresses,
    }
}

/// The attributes starting with `REQ-` that a tag of `name` knows. A tag
/// with any other is one a client must ignore (§6.3.1 of the second
/// edition), as this reader does.
pub(crate) fn knows_required(name: &str, attribute: &str) -> bool {
    matches!(name, "EXT-X-STREAM-INF" | "EXT-X-I-FRAME-STREAM-INF")
        && attribute == "REQ-VIDEO-LAYOUT"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_known_by_its_exact_name() {
        let key = known("EXT-X-KEY").unwrap();
        assert_eq!(
            (key.form, key.group, key.once, key.addresses),
            (Form::Attributes, Group::Media, false, URI)
        );
        assert_eq!(known("ext-x-key"), None);
        assert_eq!(known("EXT-X-KEY "), None);
        assert_eq!(known("EXT-X-ALLOW-CACHE"), None);
        let steering = known("EXT-X-CONTENT-STEERING").unwrap();
        assert!(steering.once);
        assert_eq!(steering.addresses, &["SERVER-URI"]);
        assert_eq!(KNOWN.len(), 32);
    }

    #[test]
    fn a_date_range_s_addresses_are_those_of_its_class() {
        let range = known("EXT-X-DATERANGE").unwrap();
        assert_eq!(
            addresses(range, Some(INTERSTITIAL)),
            &["X-ASSET-URI", "X-ASSET-LIST"]
        );
        assert_eq!(addresses(range, Some(PRELOAD)), &["X-URI"]);
        assert_eq!(addresses(range, Some("com.example.ad")), &[] as &[&str]);
        assert_eq!(addresses(range, None), &[] as &[&str]);
        let media = known("EXT-X-MEDIA").unwrap();
        assert_eq!(addresses(media, Some(INTERSTITIAL)), URI);
    }

    /// The table is built by the two helpers when the crate is compiled, so
    /// this builds each entry again while the tests run.
    #[test]
    fn each_known_tag_is_what_its_helper_makes() {
        for known in KNOWN {
            let made = if known.addresses.is_empty() {
                tag(known.name, known.form, known.group, known.once)
            } else {
                Known {
                    once: known.once,
                    ..addressing(known.name, known.group, known.addresses)
                }
            };
            assert_eq!(made, *known, "{}", known.name);
        }
    }

    #[test]
    fn only_a_variant_knows_a_required_attribute() {
        assert!(knows_required("EXT-X-STREAM-INF", "REQ-VIDEO-LAYOUT"));
        assert!(knows_required(
            "EXT-X-I-FRAME-STREAM-INF",
            "REQ-VIDEO-LAYOUT"
        ));
        assert!(!knows_required("EXT-X-STREAM-INF", "REQ-OTHER"));
        assert!(!knows_required("EXT-X-MEDIA", "REQ-VIDEO-LAYOUT"));
    }
}
