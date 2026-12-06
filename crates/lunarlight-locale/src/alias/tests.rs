use super::*;

/// The canonical form of `text` as CLDR has it, written as a tag.
fn canonical(text: &str) -> String {
    let tag: Tag = text.parse().unwrap();
    super::canonical(&tag)
        .unwrap()
        .tag()
        .unwrap()
        .as_str()
        .to_owned()
}

#[test]
fn a_deprecated_language_is_its_successor() {
    assert_eq!(canonical("iw"), "he");
    assert_eq!(canonical("in"), "id");
    assert_eq!(canonical("ji"), "yi");
    assert_eq!(canonical("mo"), "ro");
    assert_eq!(canonical("IW-il"), "he-IL");
}

#[test]
fn a_longer_or_narrower_code_is_the_one_cldr_uses() {
    assert_eq!(canonical("eng"), "en");
    assert_eq!(canonical("ger"), "de");
    assert_eq!(canonical("cmn-TW"), "zh-TW");
    assert_eq!(canonical("tl"), "fil");
}

/// CLDR keeps `no`, `nb` and `nn` apart, and gives the two grandfathered
/// tags of Norwegian their own languages.
#[test]
fn norwegian_is_as_cldr_has_it() {
    assert_eq!(canonical("no"), "no");
    assert_eq!(canonical("nb"), "nb");
    assert_eq!(canonical("nn"), "nn");
    assert_eq!(canonical("no-bok"), "nb");
    assert_eq!(canonical("no-nyn"), "nn");
    assert_eq!(canonical("no-bokmal"), "nb");
    assert_eq!(canonical("no-NO-nynorsk"), "nn-NO");
}

/// UTS #35: `sh_Arab_AQ` is `sr_Arab_AQ`, not `sr_Latn_AQ`.
#[test]
fn a_replacement_fills_only_what_the_tag_leaves_out() {
    assert_eq!(canonical("sh"), "sr-Latn");
    assert_eq!(canonical("sh-Arab-AQ"), "sr-Arab-AQ");
    assert_eq!(canonical("cnr"), "sr-ME");
    assert_eq!(canonical("cnr-AL"), "sr-AL");
}

#[test]
fn a_whole_tag_that_is_no_languageid_is_replaced_first() {
    assert_eq!(canonical("i-klingon"), "tlh");
    assert_eq!(canonical("en-GB-oed"), "en-GB-oxendict");
    assert_eq!(canonical("i-default"), "en-x-i-default");
    assert_eq!(canonical("zh-min-nan"), "nan");
    assert_eq!(canonical("zh-cmn-Hans"), "zh-Hans");
    assert_eq!(canonical("sgn-BE-FR"), "sfb");
}

#[test]
fn a_grandfathered_tag_of_a_language_and_a_variant_is_read_as_one() {
    assert_eq!(canonical("art-lojban"), "jbo");
    assert_eq!(canonical("zh-hakka"), "hak");
    assert_eq!(canonical("zh-guoyu"), "zh");
}

#[test]
fn an_extended_language_is_the_language() {
    assert_eq!(canonical("zh-yue-HK"), "yue-HK");
    assert_eq!(canonical("zh-cmn-CN"), "zh-CN");
    let stray: Tag = "en-yue".parse().unwrap();
    assert_eq!(
        super::canonical(&stray),
        Err(TagError::Unregistered {
            subtag: "yue".to_owned()
        })
    );
}

#[test]
fn a_region_script_and_variant_are_replaced_too() {
    assert_eq!(canonical("en-840"), "en-US");
    assert_eq!(canonical("my-BU"), "my-MM");
    assert_eq!(canonical("und-Qaai"), "und-Zinh");
    assert_eq!(canonical("el-polytoni"), "el-polyton");
    assert_eq!(canonical("sgn-BR"), "bzs");
    assert_eq!(canonical("aa-saaho"), "ssy");
    assert_eq!(canonical("und-aaland"), "und-AX");
    assert_eq!(canonical("sv-aaland"), "sv-AX");
    assert_eq!(canonical("fi-FI-aaland"), "fi-FI");
}

/// UTS #35: `ja-Latn-fonipa-hepburn-heploc` is `ja-Latn-alalc97-fonipa`.
#[test]
fn variants_are_replaced_together_and_kept_in_order() {
    assert_eq!(
        canonical("ja-Latn-fonipa-hepburn-heploc"),
        "ja-Latn-alalc97-fonipa"
    );
    assert_eq!(canonical("ja-Latn-heploc"), "ja-Latn-alalc97");
    assert_eq!(
        canonical("ja-Latn-alalc97-hepburn-heploc"),
        "ja-Latn-alalc97"
    );
    assert_eq!(canonical("de-fonipa-1996"), "de-1996-fonipa");
}

/// A region that was split becomes the one where the language is most
/// likely spoken, if it is one of them, and the first otherwise.
#[test]
fn a_split_region_is_the_likely_one_of_its_parts() {
    assert_eq!(canonical("ru-SU"), "ru-RU");
    assert_eq!(canonical("hy-SU"), "hy-AM");
    assert_eq!(canonical("en-SU"), "en-RU");
    assert_eq!(canonical("und-SU"), "und-RU");
    assert_eq!(canonical("sr-YU"), "sr-RS");
    assert_eq!(canonical("sr-Latn-YU"), "sr-Latn-RS");
    assert_eq!(canonical("uz-Cyrl-SU"), "uz-Cyrl-UZ");
    assert_eq!(canonical("qaa-SU"), "qaa-RU");
}

#[test]
fn what_follows_the_variants_is_kept_as_it_is_written() {
    assert_eq!(
        canonical("iw-u-nu-hebr-ca-hebrew"),
        "he-u-nu-hebr-ca-hebrew"
    );
    assert_eq!(canonical("x-ours"), "und-x-ours");
    assert_eq!(canonical("iw-x-ours"), "he-x-ours");
}

/// Held over every rule, so that a newer CLDR whose rules take more rounds
/// than there are is noticed when it is taken.
#[test]
fn every_rule_ends_in_a_canonical_tag() {
    let mut read = 0;
    let rules = cldr::rule_types();
    for typed in rules.chain(cldr::legacy_types()) {
        let Ok(tag) = typed.parse::<Tag>() else {
            continue;
        };
        let once = super::canonical(&tag).unwrap();
        let again = super::canonical(&once.tag().unwrap()).unwrap();
        assert_eq!(once, again, "{typed}");
        read += 1;
    }
    assert!(read > 800, "{read}");
}

#[test]
fn a_first_subtag_of_four_letters_is_a_script() {
    assert_eq!(canonical("Hant-TW"), "und-Hant-TW");
    assert_eq!(canonical("latn"), "und-Latn");
    let twice: Tag = "Abcd-Latn".parse().unwrap();
    assert_eq!(
        super::canonical(&twice),
        Err(TagError::Malformed {
            subtag: "Latn".to_owned()
        })
    );
    let long: Tag = format!("abcd-x-{}-ab", ["abcdefgh"; 13].join("-"))
        .parse()
        .unwrap();
    assert_eq!(super::canonical(&long), Err(TagError::TooLong));
}
