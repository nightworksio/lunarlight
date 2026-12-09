use super::*;

fn tag(text: &str) -> Tag {
    text.parse().unwrap()
}

fn maximize(text: &str) -> String {
    tag(text).maximize().unwrap().as_str().to_owned()
}

fn minimize(text: &str) -> String {
    tag(text).minimize().unwrap().as_str().to_owned()
}

/// The examples of UTS #35, Likely Subtags.
#[test]
fn the_examples_of_uts_35_are_answered() {
    assert_eq!(maximize("ZH-ZZZZ-SG"), "zh-Hans-SG");
    assert_eq!(maximize("und-TW"), "zh-Hant-TW");
    assert_eq!(maximize("und-AF"), "fa-Arab-AF");
    for one in ["fa-Arab-AF", "und-Arab-AF", "fa-AF"] {
        assert_eq!(maximize(one), "fa-Arab-AF", "{one}");
    }
    assert_eq!(minimize("zh-Hant"), "zh-TW");
    assert_eq!(minimize("zh-TW"), "zh-TW");
    assert_eq!(minimize("en-Latn"), "en");
    assert_eq!(minimize("ja-Jpan-JP"), "ja");
    assert_eq!(minimize("de-Latn-LI"), "de-LI");
}

#[test]
fn what_a_tag_leaves_out_is_added() {
    assert_eq!(maximize("en"), "en-Latn-US");
    assert_eq!(maximize("zh"), "zh-Hans-CN");
    assert_eq!(maximize("zh-Hans"), "zh-Hans-CN");
    assert_eq!(maximize("zh-Hant"), "zh-Hant-TW");
    assert_eq!(maximize("zh-TW"), "zh-Hant-TW");
    assert_eq!(maximize("zh-HK"), "zh-Hant-HK");
    assert_eq!(maximize("und-Cyrl"), "ru-Cyrl-RU");
    assert_eq!(maximize("sr-ME"), "sr-Latn-ME");
    assert_eq!(maximize("aaf"), "aaf-Mlym-IN");
    assert_eq!(maximize("avk"), "avk-Latn-001");
}

/// A subtag the tag has is kept, even where it is not the likely one.
#[test]
fn what_a_tag_has_is_kept() {
    assert_eq!(maximize("en-Cyrl"), "en-Cyrl-US");
    assert_eq!(maximize("en-DE"), "en-Latn-DE");
    assert_eq!(maximize("und-Latn"), "en-Latn-US");
    assert_eq!(maximize("und-150"), "en-Latn-150");
    assert_eq!(maximize("und-Latn-DE"), "de-Latn-DE");
    assert_eq!(maximize("xyz-Latn-US"), "xyz-Latn-US");
}

#[test]
fn what_a_tag_would_add_is_taken_away() {
    assert_eq!(minimize("en-Latn-US"), "en");
    assert_eq!(minimize("zh-Hans-CN"), "zh");
    assert_eq!(minimize("zh-Hant-TW"), "zh-TW");
    assert_eq!(minimize("sr-Latn-RS"), "sr-Latn");
    assert_eq!(minimize("sr-Cyrl-RS"), "sr");
    assert_eq!(minimize("en-Latn-GB"), "en-GB");
    assert_eq!(minimize("en-Cyrl-US"), "en-Cyrl");
    assert_eq!(minimize("xyz-Latn-US"), "xyz-Latn-US");
}

#[test]
fn und_alone_is_english() {
    assert_eq!(maximize("und"), "en-Latn-US");
    assert_eq!(minimize("und"), "en");
    assert_eq!(maximize("und-ZZ"), "en-Latn-US");
    assert_eq!(maximize("x-ours"), "en-Latn-US-x-ours");
}

/// CLDR knows the script and region of a few writing systems but not the
/// language.
#[test]
fn a_language_cldr_does_not_know_stays_und() {
    assert_eq!(maximize("und-Cpmn"), "und-Cpmn-CY");
    assert_eq!(minimize("und-Cpmn-CY"), "und-Cpmn");
}

#[test]
fn a_language_cldr_knows_nothing_of_is_refused() {
    for (unknown, language) in [
        ("qaa", "qaa"),
        ("xyz", "xyz"),
        ("qaa-Latn", "qaa"),
        ("xyz-DE", "xyz"),
        ("qaa-ZZ", "qaa"),
        ("i-klingon", "tlh"),
    ] {
        let language = language.to_owned();
        let refused = Err(TagError::NoLikelySubtags { language });
        assert_eq!(tag(unknown).maximize(), refused, "{unknown}");
        assert_eq!(tag(unknown).minimize(), refused, "{unknown}");
    }
}

#[test]
fn aliases_are_followed_first() {
    assert_eq!(maximize("iw"), "he-Hebr-IL");
    assert_eq!(maximize("in"), "id-Latn-ID");
    assert_eq!(maximize("ji"), "yi-Hebr-UA");
    assert_eq!(minimize("iw-Hebr-IL"), "he");
    assert_eq!(maximize("no"), "no-Latn-NO");
    assert_eq!(maximize("nb"), "nb-Latn-NO");
    assert_eq!(maximize("no-bok"), "nb-Latn-NO");
    assert_eq!(maximize("sh"), "sr-Latn-RS");
    assert_eq!(minimize("sh"), "sr-Latn");
    assert_eq!(maximize("art-lojban"), "jbo-Latn-001");
    assert_eq!(minimize("zh-min-nan"), "nan");
    assert_eq!(minimize("cmn-Hant-TW"), "zh-TW");
}

#[test]
fn variants_and_extensions_are_kept() {
    assert_eq!(
        maximize("de-1996-u-co-phonebk"),
        "de-Latn-DE-1996-u-co-phonebk"
    );
    assert_eq!(
        minimize("de-Latn-DE-1996-u-co-phonebk"),
        "de-1996-u-co-phonebk"
    );
    assert_eq!(maximize("sl-rozaj-biske"), "sl-Latn-SI-biske-rozaj");
    assert_eq!(minimize("zh-Hant-TW-x-ours"), "zh-TW-x-ours");
}

#[test]
fn a_tag_too_long_to_be_maximized_is_refused() {
    let long = format!("en-x-{}-abcdef", ["abcdefgh"; 13].join("-"));
    assert_eq!(long.len(), Tag::MOST_BYTES);
    assert_eq!(tag(&long).maximize(), Err(TagError::TooLong));
    // What is taken away needs no room.
    assert_eq!(tag(&long).minimize(), Ok(tag(&long)));
    assert_eq!(
        tag("en-yue").maximize(),
        Err(TagError::Unregistered {
            subtag: "yue".to_owned()
        })
    );
}

/// Held over every key CLDR has, and every tenth with a region added that
/// CLDR does not pair with it.
#[test]
fn every_likely_tag_comes_back_the_same() {
    let mut read = 0;
    for (at, key) in cldr::likely_keys().enumerate() {
        let odd = (at % 10 == 0).then(|| format!("{key}-AQ"));
        for text in [Some(key), odd].into_iter().flatten() {
            let Ok(tag) = text.parse::<Tag>() else {
                continue;
            };
            let (Ok(max), Ok(min)) = (tag.maximize(), tag.minimize()) else {
                panic!("{text}");
            };
            assert_eq!(min.maximize().as_ref(), Ok(&max), "{text}");
            assert_eq!(max.minimize().as_ref(), Ok(&min), "{text}");
            read += 1;
        }
    }
    assert!(read > 8_000, "{read}");
}
