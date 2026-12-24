use serde_json::{Value, json};

use super::*;

fn parsed(text: &str) -> Tag {
    Tag::parse(text.as_bytes()).unwrap()
}

fn read_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_tag_is_read_from_its_bytes_and_says_its_parts() {
    let tag = parsed("zh-Hant-TW");
    assert_eq!(tag.text(), "zh-Hant-TW");
    assert_eq!(
        read_json(&tag.parts()),
        json!({ "tag": "zh-Hant-TW", "language": "zh", "script": "Hant", "region": "TW" })
    );
    let every = parsed("de-gsw-Latn-CH-1996-u-co-phonebk-x-mine");
    let parts = read_json(&every.parts());
    assert_eq!(parts["extlang"], "gsw");
    assert_eq!(parts["variants"], json!(["1996"]));
    assert_eq!(parts["extensions"], "u-co-phonebk");
    assert_eq!(parts["private_use"], "x-mine");
    assert_eq!(Tag::parse(&[0xff]).unwrap_err().kind, "not_utf8");
    assert_eq!(Tag::parse(&[b'a'; 129]).unwrap_err().kind, "too_long");
}

#[test]
fn a_refusal_names_the_part_it_is_refused_for() {
    let malformed = Tag::parse(b"en-$").unwrap_err();
    assert_eq!(malformed.kind, "malformed");
    assert_eq!(malformed.detail["subtag"], "$");
    let repeated = Tag::parse(b"de-1996-1996").unwrap_err();
    assert_eq!(
        (repeated.kind, repeated.detail["subtag"].as_str()),
        ("repeated", Some("1996"))
    );
    let unregistered = parsed("xx-QQ").validate().unwrap_err();
    assert_eq!(unregistered.kind, "unregistered");
    assert!(unregistered.detail["subtag"].is_string());
    assert!(Tag::parse(&[b'a'; 129]).unwrap_err().detail.is_empty());
}

#[test]
fn a_tag_is_made_canonical_valid_and_likely() {
    assert_eq!(parsed("EN-us").canonical().text(), "en-US");
    assert_eq!(parsed("nl-BE").validate(), Ok(()));
    assert_eq!(parsed("zh-TW").maximize().unwrap().text(), "zh-Hant-TW");
    assert_eq!(parsed("zh-Hant-TW").minimize().unwrap().text(), "zh-TW");
    let unknown = parsed("qaa").maximize().unwrap_err();
    assert_eq!(unknown.kind, "no_likely_subtags");
    assert_eq!(unknown.detail["subtag"], "qaa");
    assert_eq!(
        parsed("qaa").minimize().unwrap_err().kind,
        "no_likely_subtags"
    );
}

#[test]
fn a_range_matches_the_tags_it_asks_for() {
    // A wildcard within a range matches as no subtag does, and is written
    // so.
    let range = Range::parse(b"de-*-DE").unwrap();
    assert_eq!(range.text(), "de-DE");
    assert!(range.matches(&parsed("de-Latn-DE")));
    assert!(!range.matches(&parsed("de-CH")));
    let of = Range::of(&parsed("nl"));
    assert_eq!(of.text(), "nl");
    assert!(of.matches(&parsed("nl-BE")));
    assert_eq!(Range::parse(b"-").unwrap_err().kind, "malformed");
}

#[test]
fn a_choice_among_tags_answers_with_its_position() {
    let available = r#"["en", "nl-BE", "nl"]"#;
    assert_eq!(filter(r#"["nl"]"#, available).unwrap(), "[1,2]");
    assert_eq!(lookup(r#"["nl-NL", "en"]"#, available).unwrap(), "2");
    assert_eq!(lookup(r#"["fr"]"#, available).unwrap(), "null");
    assert_eq!(filter("[1]", available).unwrap_err().kind, "request");
    assert_eq!(
        filter(r#"["nl"]"#, r#"["-"]"#).unwrap_err().kind,
        "malformed"
    );
    assert_eq!(lookup(r#"["-"]"#, available).unwrap_err().kind, "malformed");
    assert_eq!(
        fallbacks(r#"["nl-BE", "en"]"#).unwrap(),
        r#"["nl-BE","nl","en"]"#
    );
    assert_eq!(fallbacks(r#"["-"]"#).unwrap_err().kind, "malformed");
    assert_eq!(shortened("zh-Hant-TW"), r#"["zh-Hant-TW","zh-Hant","zh"]"#);
}

#[test]
fn a_header_says_what_is_asked_for_and_what_is_refused() {
    let accept = AcceptLanguage::read(b"nl-BE, nl;q=0.8, fr;q=0, \xff;q=0.5");
    assert_eq!(accept.ranges(), r#"["nl-BE","nl"]"#);
    assert_eq!(accept.refused(), r#"["fr"]"#);
    assert_eq!(accept.lookup(r#"["fr", "nl"]"#).unwrap(), "1");
    assert_eq!(accept.lookup(r#"["fr"]"#).unwrap(), "null");
    assert_eq!(accept.lookup("{}").unwrap_err().kind, "request");
}

#[test]
fn a_language_is_read_and_written_as_a_system_spells_it() {
    let read = read_spelled("posix", b"pt_BR.UTF-8").unwrap();
    assert_eq!(read.text(), "pt-BR");
    assert_eq!(write_spelled("android", &read).unwrap(), "pt-rBR");
    assert_eq!(
        write_spelled("underscored", &parsed("zh-Hant-TW")).unwrap(),
        "zh_Hant_TW"
    );
    let unspellable = write_spelled("posix", &parsed("en-x-mine")).unwrap_err();
    assert_eq!(unspellable.kind, "unspellable");
    assert!(unspellable.detail["subtag"].is_string());
    assert_eq!(read_spelled("posix", b"$").unwrap_err().kind, "malformed");
    assert_eq!(read_spelled("klingon", b"en").unwrap_err().kind, "request");
    assert_eq!(write_spelled("klingon", &read).unwrap_err().kind, "request");
    assert_eq!(write_spelled("bcp47", &read).unwrap(), "pt-BR");
}

#[test]
fn a_language_is_read_in_whichever_system_wrote_it() {
    let (read, spelling) = read_any_spelled(b"pt-rBR").unwrap();
    assert_eq!((read.text().as_str(), spelling), ("pt-BR", "android"));
    let (read, spelling) = read_any_spelled(b"sr_RS@latin").unwrap();
    assert_eq!((read.text().as_str(), spelling), ("sr-Latn-RS", "posix"));
    let refused = read_any_spelled(b"de_DE@euro").unwrap_err();
    assert_eq!(refused.kind, "unspellable");
    assert_eq!(refused.detail["subtag"], "euro");
    assert_eq!(read_any_spelled(b"pt_\xffBR").unwrap_err().kind, "not_utf8");
}

#[test]
fn a_language_is_named_and_says_its_direction() {
    let tag = parsed("nl-BE");
    assert_eq!(tag.english_name().as_deref(), Some("Flemish"));
    assert_eq!(tag.own_name().as_deref(), Some("Vlaams"));
    assert_eq!(tag.direction(), "ltr");
    assert_eq!(parsed("x-ours").english_name(), None);
    assert_eq!(parsed("tl").own_name(), None);
    assert_eq!(parsed("und-IL").direction(), "rtl");
    let named = |name: &[u8]| Tag::named(name).map(|tag| tag.text());
    assert_eq!(named("VOLAPÜK".as_bytes()).as_deref(), Some("vo"));
    assert_eq!(named(b"Klingon "), None);
    assert_eq!(named(b"Dutch\xFF"), None);
}

#[test]
fn a_language_says_what_is_known_of_how_it_addresses_its_reader() {
    assert_eq!(
        read_json(&parsed("en-GB").addressing()),
        json!({ "addressing": "one_way" })
    );
    assert_eq!(
        read_json(&parsed("sv").addressing()),
        json!({ "addressing": "unknown" })
    );
    let dutch = read_json(&parsed("nl-BE").addressing());
    assert_eq!(dutch["addressing"], "words");
    let plain = json!({ "exact": false, "ambiguous": false, "ambiguous_at_start": false });
    let word = |text: &str| {
        let mut word = plain.clone();
        word["word"] = json!(text);
        word
    };
    assert_eq!(
        dutch["formal"],
        json!([word("u"), word("uw"), word("uwe"), word("uzelf")])
    );
    assert_eq!(dutch["informal"][1], word("jij"));
    assert_eq!(dutch["informal"].as_array().unwrap().len(), 7);
    // Each mark of a word is told by its own name.
    let german = read_json(&parsed("de").addressing());
    assert_eq!(
        german["formal"][0],
        json!({ "word": "Sie", "exact": true, "ambiguous": false, "ambiguous_at_start": true })
    );
    let french = read_json(&parsed("fr").addressing());
    assert_eq!(
        french["formal"][0],
        json!({ "word": "vous", "exact": false, "ambiguous": true, "ambiguous_at_start": false })
    );
}

#[test]
fn the_words_of_address_in_a_text_are_told_with_their_bytes() {
    assert_eq!(
        read_json(&parsed("de").address_marks("Sie haben für Sie, und du")),
        json!({ "addressing": "words", "marks": [
            { "address": "formal", "word": "Sie", "ambiguous": true, "start": 0, "end": 3 },
            { "address": "formal", "word": "Sie", "ambiguous": false, "start": 15, "end": 18 },
            { "address": "informal", "word": "du", "ambiguous": false, "start": 24, "end": 26 },
        ] })
    );
    assert_eq!(
        read_json(&parsed("de").address_marks("durch")),
        json!({ "addressing": "words", "marks": [] })
    );
    // A language with one way, and one nothing is known of, have no list.
    assert_eq!(
        read_json(&parsed("en").address_marks("you")),
        json!({ "addressing": "one_way" })
    );
    assert_eq!(
        read_json(&parsed("sv").address_marks("du")),
        json!({ "addressing": "unknown" })
    );
}

#[test]
fn a_code_of_iso_639_1_is_one_of_its_183() {
    assert!(is_iso_639_1(b"NL"));
    assert!(!is_iso_639_1(b"iw"));
    assert!(!is_iso_639_1(b"\xFF\xFE"));
}

#[test]
fn a_refusal_a_host_makes_is_the_one_the_engine_tells() {
    use lunarlight_locale::TagError;
    let part = || "x".to_owned();
    let every = [
        ("too_long", TagError::TooLong),
        ("not_utf8", TagError::NotUtf8),
        ("malformed", TagError::Malformed { subtag: part() }),
        ("repeated", TagError::Repeated { subtag: part() }),
        ("unregistered", TagError::Unregistered { subtag: part() }),
        ("unspellable", TagError::Unspellable { part: part() }),
        (
            "no_likely_subtags",
            TagError::NoLikelySubtags { language: part() },
        ),
    ];
    for (kind, engine) in every {
        let made = refused(kind, r#"{ "subtag": "x" }"#).unwrap();
        assert_eq!(made, crate::failure::tag(&engine), "{kind}");
        assert_eq!(made.kind, kind);
    }
    let none = refused("malformed", "{}").unwrap();
    assert_eq!(none.detail["subtag"], "");
    for (kind, about) in [("acme", "{}"), ("malformed", r#"{ "part": "x" }"#)] {
        assert_eq!(refused(kind, about).unwrap_err().kind, "request");
    }
}
