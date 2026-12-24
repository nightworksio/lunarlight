//! `locale`: what the vectors do not ask of a tag, a range and a header,
//! answered as the bridge answers it.

use lunarlight_bridge::locale as bridge;
use lunarlight_c::locale::{LunarlightRange, lunarlight_range_free};
use lunarlight_c::locale::{
    lunarlight_accept_language_ranges, lunarlight_locale_read_any_spelled,
    lunarlight_locale_refused, lunarlight_range_matches, lunarlight_range_of,
    lunarlight_range_text, lunarlight_tag_address_marks, lunarlight_tag_addressing,
    lunarlight_tag_canonical, lunarlight_tag_direction, lunarlight_tag_free, lunarlight_tag_named,
    lunarlight_tag_parse, lunarlight_tag_text, lunarlight_tag_validate,
};

use super::surface::locale::{AcceptLanguage, Range, Tag, read_any_spelled, read_spelled};
use super::surface::{self, Out, Owned, called, checked};
use super::{NOT_UTF8, NOWHERE, declined, nowhere, said};

fn tag(text: &str) -> Tag {
    Tag::parse(text.as_bytes()).unwrap()
}

/// The range of `tag`, as `lunarlight_range_of` hands it over.
fn range_of(tag: &Tag) -> Owned<LunarlightRange> {
    let made = called(|out, failure| lunarlight_range_of(tag.0.lent(), out, failure));
    Owned::new(made.unwrap(), lunarlight_range_free)
}

fn text_of(range: &Owned<LunarlightRange>) -> String {
    surface::text(called(|out, failure| lunarlight_range_text(range.lent(), out, failure)).unwrap())
}

fn matches(range: &Owned<LunarlightRange>, tag: &Tag) -> bool {
    called(|out, failure| lunarlight_range_matches(range.lent(), tag.0.lent(), out, failure))
        .unwrap()
}

#[test]
fn a_range_matches_the_tags_it_asks_for() {
    let range = Range::parse(b"de-*-DE").unwrap();
    assert_eq!(text_of(&range.0), "de-DE");
    assert!(matches(&range.0, &tag("de-Latn-DE")));
    assert!(!matches(&range.0, &tag("de-CH")));
    let of = range_of(&tag("nl"));
    assert_eq!(text_of(&of), "nl");
    assert!(matches(&of, &tag("nl-BE")));
    assert_eq!(declined(Range::parse(b"-")).kind, "malformed");
    let unmatched = called(|out, failure| lunarlight_range_matches(of.lent(), None, out, failure));
    assert_eq!(
        said(&unmatched.unwrap_err()),
        ("request", "the tag is null")
    );
    let untold = called(|out, failure| lunarlight_range_text(None, out, failure));
    assert_eq!(said(&declined(untold)), ("request", "the range is null"));
    let unmade = called(|out, failure| lunarlight_range_of(None, out, failure));
    assert_eq!(said(&declined(unmade)), ("request", "the tag is null"));
}

#[test]
fn a_tag_answers_as_the_bridge_s_does() {
    let parsed = tag("EN-latn-us");
    let bridged = bridge::Tag::parse(b"EN-latn-us").unwrap();
    assert_eq!(parsed.text(), bridged.text());
    assert_eq!(parsed.parts(), bridged.parts());
    assert_eq!(parsed.canonical().text(), bridged.canonical().text());
    assert_eq!(
        parsed.maximize().unwrap().text(),
        bridged.maximize().unwrap().text()
    );
    assert_eq!(
        parsed.minimize().unwrap().text(),
        bridged.minimize().unwrap().text()
    );
    assert_eq!(parsed.english_name(), bridged.english_name());
    assert_eq!(parsed.own_name(), bridged.own_name());
    assert_eq!(parsed.direction(), bridged.direction());
    assert_eq!(tag("ar").direction(), "rtl");
    assert_eq!(parsed.addressing(), bridged.addressing());
    assert_eq!(parsed.addressing(), r#"{"addressing":"one_way"}"#);
    let (german, bridged_german) = (tag("de"), bridge::Tag::parse(b"de").unwrap());
    assert_eq!(german.addressing(), bridged_german.addressing());
    let text = "Haben Sie für dich";
    assert_eq!(
        german.address_marks(text),
        bridged_german.address_marks(text)
    );
    assert!(german.address_marks(text).contains(r#""start":15"#));
    assert_eq!(parsed.address_marks(text), r#"{"addressing":"one_way"}"#);
    let unread = called(
        |out: Option<&mut Out<lunarlight_c::LunarlightBuffer>>, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_tag_address_marks(german.0.lent(), NOT_UTF8.as_ptr(), 2, out, failure)
            }
        },
    );
    assert_eq!(
        said(&declined(unread)),
        ("request", "the text is not UTF-8")
    );
    assert_eq!(parsed.validate(), bridged.validate());
    assert_eq!(
        tag("qqq").validate(),
        bridge::Tag::parse(b"qqq").unwrap().validate()
    );
    assert_eq!(
        tag("zxx").own_name(),
        bridge::Tag::parse(b"zxx").unwrap().own_name()
    );
    assert_eq!(
        Tag::named(b"Dutch").map(|named| named.text()).as_deref(),
        Some("nl")
    );
    assert!(Tag::named(b"Klingonese").is_none());
    assert_eq!(
        declined(Tag::parse(NOT_UTF8)).kind,
        bridge::Tag::parse(NOT_UTF8).err().unwrap().kind
    );
    assert!(Tag::named(NOT_UTF8).is_none());
    let lost = nowhere(|failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_tag_named(b"Dutch".as_ptr(), 5, None, failure) }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
}

#[test]
fn a_tag_that_is_not_there_is_refused_by_every_call() {
    for refused in [
        declined(called(|out, failure| {
            lunarlight_tag_text(None, out, failure)
        })),
        declined(called(|out, failure| {
            lunarlight_tag_canonical(None, out, failure)
        })),
        declined(called(|out, failure| {
            lunarlight_tag_direction(None, out, failure)
        })),
        declined(checked(|failure| lunarlight_tag_validate(None, failure))),
    ] {
        assert_eq!(said(&refused), ("request", "the tag is null"));
    }
    for refused in [
        declined(called(|out, failure| {
            lunarlight_tag_addressing(None, out, failure)
        })),
        declined(called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_tag_address_marks(None, b"du".as_ptr(), 2, out, failure) }
        })),
    ] {
        assert_eq!(said(&refused), ("request", "the tag is null"));
    }
    let lost = nowhere(|failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_tag_parse(b"nl".as_ptr(), 2, None, failure) }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
    lunarlight_tag_free(None);
}

#[test]
fn a_header_is_read_as_the_bridge_reads_it() {
    let header = b"nl-BE, en;q=0.5, *;q=0.1, x;q=2";
    let read = AcceptLanguage::read(header);
    let bridged = bridge::AcceptLanguage::read(header);
    assert_eq!(read.ranges(), bridged.ranges());
    assert_eq!(read.refused(), bridged.refused());
    for available in [r#"["en", "nl"]"#, "{"] {
        assert_eq!(read.lookup(available), bridged.lookup(available));
    }
    let unread = called(|out, failure| lunarlight_accept_language_ranges(None, out, failure));
    assert_eq!(said(&declined(unread)), ("request", "the header is null"));
}

#[test]
fn a_tag_is_read_and_written_in_each_spelling_as_the_bridge_does() {
    let (tag, spelling) = read_any_spelled(b"nl_BE").unwrap();
    let (bridged, bridged_spelling) = bridge::read_any_spelled(b"nl_BE").unwrap();
    assert_eq!((tag.text(), spelling), (bridged.text(), bridged_spelling));
    assert_eq!(
        declined(read_any_spelled(b"-")).kind,
        bridge::read_any_spelled(b"-").err().unwrap().kind
    );
    assert_eq!(read_spelled("posix", b"nl_BE").unwrap().text(), "nl-BE");
    assert_eq!(declined(read_spelled("morse", b"nl")).kind, "request");
    let lost = called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_locale_read_any_spelled(b"nl".as_ptr(), 2, out, None, failure) }
    });
    assert_eq!(said(&declined(lost)), ("request", NOWHERE));
}

#[test]
fn a_refusal_a_host_makes_is_the_engine_s() {
    for (kind, about) in [
        ("malformed", r#"{ "subtag": "x" }"#),
        ("malformed", "{}"),
        ("acme", "{}"),
        ("malformed", r#"{ "part": "x" }"#),
    ] {
        let made = called(|out, failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_locale_refused(
                    kind.as_ptr(),
                    kind.len(),
                    about.as_ptr(),
                    about.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            made.map(surface::failed),
            bridge::refused(kind, about),
            "{kind}"
        );
    }
    let unread = called(
        |out: Option<&mut Out<lunarlight_c::LunarlightFailure>>, failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_locale_refused(NOT_UTF8.as_ptr(), 2, b"{}".as_ptr(), 2, out, failure)
            }
        },
    );
    assert_eq!(
        said(&declined(unread)),
        ("request", "the text is not UTF-8")
    );
}
