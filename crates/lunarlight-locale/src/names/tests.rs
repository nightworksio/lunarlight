use super::*;

fn tag(text: &str) -> Tag {
    text.parse().unwrap()
}

fn named(name: &str) -> Option<String> {
    Tag::named(name).map(|tag| tag.as_str().to_owned())
}

#[test]
fn a_code_and_its_name_name_each_other() {
    assert_eq!(tag("nl").english_name(), Some("Dutch"));
    assert_eq!(tag("tw").english_name(), Some("Twi"));
    assert_eq!(tag("xx").english_name(), None);
    assert_eq!(named("Dutch").as_deref(), Some("nl"));
    assert_eq!(named("Norwegian Bokmål").as_deref(), Some("nb"));
    assert_eq!(named("nl"), None);
    assert_eq!(named("Nederlands").as_deref(), Some("nl"));
}

#[test]
fn every_key_and_every_name_is_held_once() {
    assert_eq!(tag("aa").english_name(), Some("Afar"));
    assert_eq!(tag("zu").english_name(), Some("Zulu"));
    let english: Vec<_> = ENGLISH.split('|').collect();
    let own: Vec<_> = OWN.split('|').collect();
    let keys: Vec<_> = KEYS.split(' ').collect();
    assert_eq!(keys.len(), 668);
    assert_eq!((english.len(), own.len()), (keys.len(), keys.len()));
    for ((key, english), own) in keys.into_iter().zip(english).zip(own) {
        assert_eq!(tag(key).as_str(), key, "a key is a tag in its own case");
        assert_eq!(tag(key).english_name(), Some(english), "{key}");
        assert_eq!(named(english).as_deref(), Some(key), "{english}");
        if !own.is_empty() {
            assert_eq!(tag(key).own_name(), Some(own), "{key}");
            assert_eq!(named(own).as_deref(), Some(key), "{own}");
        }
    }
}

#[test]
fn a_tag_is_named_by_its_longest_form_that_has_a_name() {
    assert_eq!(tag("nl-BE").english_name(), Some("Flemish"));
    assert_eq!(tag("nl-BE").own_name(), Some("Vlaams"));
    assert_eq!(tag("nl-SR").english_name(), Some("Dutch"));
    assert_eq!(
        tag("zh-Hant-TW").english_name(),
        Some("Traditional Chinese")
    );
    assert_eq!(tag("en-Latn-GB").english_name(), Some("British English"));
    // CLDR names `pt-PT` in Portuguese, and not `pt-BR`, which is `pt` itself.
    assert_eq!(tag("pt-PT").own_name(), Some("português europeu"));
    assert_eq!(tag("pt-BR").own_name(), Some("português"));
    assert_eq!(
        tag("es-419-u-ca-gregory").english_name(),
        Some("Latin American Spanish")
    );
}

#[test]
fn a_tag_is_named_once_it_is_canonical() {
    assert_eq!(tag("iw").english_name(), Some("Hebrew"));
    assert_eq!(tag("iw").own_name(), Some("עברית"));
    assert_eq!(tag("i-klingon").english_name(), Some("Klingon"));
    // CLDR's aliases would make `tl` Filipino and `sh` Serbian; the registry
    // keeps both, and CLDR names both.
    assert_eq!(tag("tl").english_name(), Some("Tagalog"));
    assert_eq!(tag("tl").own_name(), None);
    assert_eq!(tag("sh").english_name(), Some("Serbo-Croatian"));
    assert_eq!(tag("x-ours").english_name(), None);
}

#[test]
fn own_names_are_written_as_cldr_writes_them() {
    assert_eq!(tag("fr").own_name(), Some("français"));
    assert_eq!(tag("zh").own_name(), Some("中文"));
    assert_eq!(tag("en").own_name(), Some("English"));
}

#[test]
fn a_name_is_matched_without_case_or_accents() {
    for name in ["volapük", "VOLAPÜK", "Volapuk", "Volapu\u{308}k"] {
        assert_eq!(named(name).as_deref(), Some("vo"), "{name}");
    }
    assert_eq!(named("NORSK BOKMAL").as_deref(), Some("nb"));
    assert_eq!(named("FRANÇAIS").as_deref(), Some("fr"));
    assert_eq!(named("ΕΛΛΗΝΙΚΆ").as_deref(), Some("el"));
    assert_eq!(named("РУССКИЙ").as_deref(), Some("ru"));
}

#[test]
fn a_name_is_the_whole_text() {
    assert_eq!(named(""), None);
    assert_eq!(named(" Dutch"), None);
    assert_eq!(named("Dutch "), None);
    assert_eq!(named("Dutc"), None);
    assert_eq!(named("Dutchh"), None);
    // A mark the table does not hold is matched as it is, and no name has
    // it.
    assert_eq!(named("Dutch\u{360}"), None);
    assert_eq!(named(&"Dutch".repeat(10_000)), None);
}

#[test]
fn a_character_folds_as_the_table_says() {
    let folded = |text: &str| folded(text).collect::<String>();
    assert_eq!(folded("ABC xyz"), "abc xyz");
    assert_eq!(folded("Straße"), "strasse");
    assert_eq!(folded("Øre"), "øre");
    assert_eq!(folded("e\u{301}"), "e");
    assert_eq!(folded("中文"), "中文");
}
