use super::*;

fn to(service: Service, tag: &str) -> String {
    code(service, &tag.parse::<Tag>().unwrap(), Way::To)
}

fn from(service: Service, tag: &str) -> String {
    code(service, &tag.parse::<Tag>().unwrap(), Way::From)
}

#[test]
fn deepl_names_the_language_it_translates_from_alone() {
    assert_eq!(from(Service::DeepL, "en-GB"), "EN");
    assert_eq!(from(Service::DeepL, "zh-Hant"), "ZH");
    assert_eq!(from(Service::DeepL, "no"), "NB");
    assert_eq!(from(Service::Azure, "zh-TW"), "zh-Hant");
}

#[test]
fn deepl_parts_english_portuguese_chinese_and_spanish() {
    let cases = [
        ("en", "EN-US"),
        ("en-VI", "EN-US"),
        ("en-IE", "EN-GB"),
        ("pt", "PT-BR"),
        ("pt-BR", "PT-BR"),
        ("pt-MZ", "PT-PT"),
        ("zh", "ZH-HANS"),
        ("zh-Hant", "ZH-HANT"),
        ("zh-MO", "ZH-HANT"),
        ("zh-Hans-HK", "ZH-HANS"),
        ("zh-SG", "ZH-HANS"),
        ("zh-US", "ZH-HANT"),
        ("cmn-Hant", "ZH-HANT"),
        ("zh-cmn-TW", "ZH-HANT"),
        ("zh-yue", "YUE"),
        ("iw", "HE"),
        ("in-ID", "ID"),
        ("es-AR", "ES-419"),
        ("es-US", "ES-419"),
        ("es", "ES"),
        ("es-ES", "ES"),
        ("nb", "NB"),
        ("no", "NB"),
        ("fr-CA", "FR"),
    ];
    for (tag, code) in cases {
        assert_eq!(to(Service::DeepL, tag), code, "{tag}");
    }
}

#[test]
fn google_parts_chinese_portuguese_and_canadian_french() {
    for service in [Service::Google, Service::GoogleBasic] {
        assert_eq!(to(service, "zh"), "zh-CN");
        assert_eq!(to(service, "zh-HK"), "zh-TW");
        assert_eq!(to(service, "pt"), "pt");
        assert_eq!(to(service, "pt-AO"), "pt-PT");
        assert_eq!(to(service, "fr-CA"), "fr-CA");
        assert_eq!(to(service, "fr-CH"), "fr");
        assert_eq!(to(service, "sr-Latn"), "sr");
        assert_eq!(to(service, "en-GB"), "en");
    }
}

#[test]
fn azure_parts_by_script_where_it_translates_them_apart() {
    let cases = [
        ("zh-TW", "zh-Hant"),
        ("zh", "zh-Hans"),
        ("pt-PT", "pt-pt"),
        ("pt-BR", "pt"),
        ("sr", "sr-Cyrl"),
        ("sr-Latn-RS", "sr-Latn"),
        ("sr-ME", "sr-Latn"),
        ("mn", "mn-Cyrl"),
        ("mn-Mong", "mn-Mong"),
        ("mn-CN", "mn-Mong"),
        ("iw", "he"),
        ("prs", "prs"),
        ("kmr", "kmr"),
        ("gom", "gom"),
        ("no", "nb"),
        ("fr-CA", "fr-ca"),
        ("fr-FR", "fr"),
    ];
    for (tag, code) in cases {
        assert_eq!(to(Service::Azure, tag), code, "{tag}");
    }
}

#[test]
fn libretranslate_parts_chinese_and_brazilian_portuguese_and_writes_norwegian_as_bokmal() {
    assert_eq!(to(Service::LibreTranslate, "zh-Hant"), "zh-Hant");
    assert_eq!(to(Service::LibreTranslate, "zh-CN"), "zh-Hans");
    assert_eq!(to(Service::LibreTranslate, "pt-BR"), "pt-BR");
    assert_eq!(to(Service::LibreTranslate, "pt"), "pt");
    assert_eq!(to(Service::LibreTranslate, "sr-Latn"), "sr");
    assert_eq!(to(Service::LibreTranslate, "no"), "nb");
    assert_eq!(from(Service::LibreTranslate, "no"), "nb");
    assert_eq!(to(Service::LibreTranslate, "nb"), "nb");
    assert_eq!(to(Service::LibreTranslate, "nn"), "nn");
    assert_eq!(to(Service::LibreTranslate, "fr-CA"), "fr");
}

#[test]
fn a_tag_with_no_language_is_written_as_und() {
    let private = "x-private".parse::<Tag>().unwrap();
    assert_eq!(code(Service::Azure, &private, Way::To), "und");
    assert_eq!(code(Service::DeepL, &private, Way::To), "UND");
}

#[test]
fn a_detected_language_is_read_as_a_tag_in_any_case() {
    assert_eq!(detected(Some("EN")), Some("en".parse::<Tag>().unwrap()));
    assert_eq!(
        detected(Some("zh_hant")),
        Some("zh-Hant".parse::<Tag>().unwrap())
    );
    assert_eq!(detected(Some("")), None);
    assert_eq!(detected(None), None);
    assert_eq!(detected(Some("not a tag!")), None);
    assert_eq!(detected(Some("x-private")), None);
}

#[test]
fn the_region_lists_are_upper_case_and_held_once() {
    for list in [
        &US_ENGLISH[..],
        &BRAZILIAN_PORTUGUESE[..],
        &LATIN_AMERICAN_SPANISH[..],
    ] {
        let mut sorted = list.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), list.len());
        assert!(list.iter().all(|region| {
            region
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        }));
    }
}
