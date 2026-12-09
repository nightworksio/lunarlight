use super::*;

const EVERY: [Spelling; 3] = [Spelling::Posix, Spelling::Android, Spelling::Underscored];

fn tag(text: &str) -> Tag {
    text.parse().unwrap()
}

/// `tag` in `spelling`, after checking that reading it gives `tag` back.
fn spell(spelling: Spelling, text: &str) -> String {
    let tag = tag(text);
    let written = spelling.write(&tag).unwrap();
    assert_eq!(spelling.read(&written), Ok(tag), "{written} is read back");
    written
}

/// The tag `text` reads as, after checking that writing it gives `written`.
fn read(spelling: Spelling, text: &str, written: &str) -> String {
    let tag = spelling.read(text).unwrap();
    assert_eq!(spelling.write(&tag).as_deref(), Ok(written), "{text}");
    tag.as_str().to_owned()
}

fn kind(result: Result<impl std::fmt::Debug, TagError>) -> &'static str {
    result.unwrap_err().kind()
}

fn part(result: Result<impl std::fmt::Debug, TagError>) -> String {
    match result.unwrap_err() {
        TagError::Unspellable { part } => part,
        TagError::Malformed { subtag } => subtag,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_language_is_spelled_as_its_system_does() {
    assert_eq!(spell(Spelling::Underscored, "pt-BR"), "pt_BR");
    assert_eq!(spell(Spelling::Underscored, "zh-Hant-TW"), "zh_Hant_TW");
    assert_eq!(spell(Spelling::Posix, "pt-BR"), "pt_BR");
    assert_eq!(spell(Spelling::Posix, "es-419"), "es_419");
    assert_eq!(spell(Spelling::Posix, "nl"), "nl");
    assert_eq!(spell(Spelling::Android, "ro"), "ro");
    assert_eq!(spell(Spelling::Android, "pt-BR"), "pt-rBR");
    assert_eq!(spell(Spelling::Android, "fil-PH"), "fil-rPH");
    assert_eq!(spell(Spelling::Android, "es-419"), "b+es+419");
    assert_eq!(spell(Spelling::Android, "sr-Latn"), "b+sr+Latn");
    assert_eq!(spell(Spelling::Android, "sr-Latn-RS"), "b+sr+Latn+RS");
    assert_eq!(spell(Spelling::Android, "de-CH-1901"), "b+de+CH+1901");
    assert_eq!(spell(Spelling::Android, "de-1996"), "b+de+1996");
    assert_eq!(
        spell(Spelling::Android, "sr-Latn-RS-ekavsk"),
        "b+sr+Latn+RS+ekavsk"
    );
}

#[test]
fn a_gettext_modifier_is_a_script_or_a_variant() {
    assert_eq!(spell(Spelling::Posix, "sr-Latn"), "sr@latin");
    assert_eq!(spell(Spelling::Posix, "sr-Cyrl-RS"), "sr_RS@cyrillic");
    assert_eq!(spell(Spelling::Posix, "ks-Deva-IN"), "ks_IN@devanagari");
    assert_eq!(spell(Spelling::Posix, "ku-Arab"), "ku@arabic");
    assert_eq!(spell(Spelling::Posix, "ca-valencia"), "ca@valencia");
    assert_eq!(spell(Spelling::Posix, "ca-ES-valencia"), "ca_ES@valencia");
    assert_eq!(spell(Spelling::Posix, "de-1996"), "de@1996");

    let posix = |text, written| read(Spelling::Posix, text, written);
    assert_eq!(posix("sr@latin", "sr@latin"), "sr-Latn");
    assert_eq!(posix("sr_RS@latin", "sr_RS@latin"), "sr-Latn-RS");
    assert_eq!(posix("uz@cyrillic", "uz@cyrillic"), "uz-Cyrl");
    assert_eq!(posix("be@tarask", "be@tarask"), "be-tarask");
    assert_eq!(posix("ca_ES@valencia", "ca_ES@valencia"), "ca-ES-valencia");
    assert_eq!(posix("SR_rs@LATIN", "sr_RS@latin"), "sr-Latn-RS");
}

#[test]
fn a_utf8_codeset_is_read_and_never_written() {
    let posix = |text, written| read(Spelling::Posix, text, written);
    assert_eq!(posix("pt_BR.UTF-8", "pt_BR"), "pt-BR");
    assert_eq!(posix("pt_BR.utf8", "pt_BR"), "pt-BR");
    assert_eq!(posix("sr_RS.UTF-8@latin", "sr_RS@latin"), "sr-Latn-RS");
    assert_eq!(posix("nl.U_T_F_8", "nl"), "nl");

    let refused = |text| part(Spelling::Posix.read(text));
    assert_eq!(refused("de_DE.ISO-8859-1"), "ISO-8859-1");
    assert_eq!(refused("ja_JP.eucJP"), "eucJP");
    assert_eq!(refused("nl.utf"), "utf");
    assert_eq!(refused("nl.utf88"), "utf88");
    assert_eq!(refused("nl.UTF-8.x"), "UTF-8.x");
    assert_eq!(kind(Spelling::Posix.read("pt_BR.")), "malformed");
    assert_eq!(kind(Spelling::Posix.read("pt_BR.@latin")), "malformed");
}

#[test]
fn a_posix_name_with_no_tag_is_refused() {
    let refused = |text| {
        let error = Spelling::Posix.read(text).unwrap_err();
        (error.kind(), part(Err::<(), _>(error)))
    };
    let unspellable = |part: &str| ("unspellable", part.to_owned());
    let malformed = |subtag: &str| ("malformed", subtag.to_owned());
    assert_eq!(refused("de_DE@euro"), unspellable("euro"));
    assert_eq!(refused("sr@ijekavianlatin"), unspellable("ijekavianlatin"));
    assert_eq!(refused("sr@Latn"), unspellable("Latn"));
    assert_eq!(refused("C"), unspellable("C"));
    assert_eq!(refused("C.UTF-8"), unspellable("C"));
    assert_eq!(refused("POSIX"), unspellable("POSIX"));
    // The grandfathered `zh-hakka`, whose parts mean nothing apart.
    assert_eq!(refused("zh@hakka"), unspellable("zh-hakka"));
    assert_eq!(refused("art@lojban"), unspellable("art-lojban"));

    assert_eq!(refused(""), malformed(""));
    assert_eq!(refused("@latin"), malformed(""));
    assert_eq!(refused("c"), malformed("c"));
    assert_eq!(refused("abcd"), malformed("abcd"));
    assert_eq!(refused("n1"), malformed("n1"));
    assert_eq!(refused("pt-BR"), malformed("pt-BR"));
    assert_eq!(refused("pt_BRA"), malformed("BRA"));
    assert_eq!(refused("zh_Hant_TW"), malformed("Hant_TW"));
    assert_eq!(refused("sr@"), malformed(""));
    assert_eq!(refused("sr@latin@x"), malformed("latin@x"));
    assert_eq!(refused("sr@lat-in"), malformed("lat-in"));
}

#[test]
fn a_tag_without_a_posix_name_is_refused() {
    let refused = |text| part(Spelling::Posix.write(&tag(text)));
    assert_eq!(refused("zh-Hant-TW"), "Hant");
    assert_eq!(refused("sr-Latn-ekavsk"), "ekavsk");
    assert_eq!(refused("de-1996-fonipa"), "fonipa");
    assert_eq!(refused("de-u-co-phonebk"), "u-co-phonebk");
    assert_eq!(refused("en-x-ours"), "x-ours");
    assert_eq!(refused("x-klingon"), "x-klingon");
    assert_eq!(refused("i-klingon"), "i-klingon");
    assert_eq!(refused("zh-yue-HK"), "yue");
    assert_eq!(refused("abcde"), "abcde");
    assert_eq!(refused("xx-latin"), "latin");
    assert_eq!(refused("xx-cyrillic"), "cyrillic");
    assert_eq!(refused("xx-arabic"), "arabic");
}

#[test]
fn an_android_qualifier_is_read_in_either_form() {
    let android = |text, written| read(Spelling::Android, text, written);
    assert_eq!(android("pt", "pt"), "pt");
    assert_eq!(android("pt-rBR", "pt-rBR"), "pt-BR");
    assert_eq!(android("PT-Rbr", "pt-rBR"), "pt-BR");
    assert_eq!(android("b+pt+BR", "pt-rBR"), "pt-BR");
    assert_eq!(android("B+SR+latn", "b+sr+Latn"), "sr-Latn");
    assert_eq!(android("b+es+419", "b+es+419"), "es-419");
    assert_eq!(android("b+car", "b+car"), "car");
    assert_eq!(android("b+car+VE", "b+car+VE"), "car-VE");
}

#[test]
fn an_android_qualifier_with_no_tag_is_refused() {
    let refused = |text| {
        let error = Spelling::Android.read(text).unwrap_err();
        (error.kind(), part(Err::<(), _>(error)))
    };
    let unspellable = |part: &str| ("unspellable", part.to_owned());
    let malformed = |subtag: &str| ("malformed", subtag.to_owned());
    assert_eq!(refused("car"), malformed("car"));
    assert_eq!(refused("CAR-rVE"), malformed("CAR"));
    assert_eq!(refused("p"), malformed("p"));
    assert_eq!(refused("abcd"), malformed("abcd"));
    assert_eq!(refused("pt-BR"), malformed("BR"));
    assert_eq!(refused("pt-rB"), malformed("rB"));
    assert_eq!(refused("pt-rBRA"), malformed("rBRA"));
    assert_eq!(refused("pt-r12"), malformed("r12"));
    assert_eq!(refused("es-r419"), malformed("r419"));
    assert_eq!(refused("pt-rBR-x"), malformed("rBR-x"));
    assert_eq!(refused("b+pt-BR"), malformed("pt-BR"));
    assert_eq!(refused("b+"), malformed(""));
    assert_eq!(refused("b+zh+yue"), unspellable("yue"));
    assert_eq!(refused("b+i+klingon"), unspellable("i-klingon"));
    assert_eq!(refused("b+de+1996+fonipa"), unspellable("fonipa"));
    assert_eq!(refused("b+en+u+ca+buddhist"), unspellable("u-ca-buddhist"));
}

#[test]
fn a_tag_without_an_android_qualifier_is_refused() {
    let refused = |text| part(Spelling::Android.write(&tag(text)));
    assert_eq!(refused("zh-yue"), "yue");
    assert_eq!(refused("abcde-DE"), "abcde");
    assert_eq!(refused("sl-rozaj-biske"), "biske");
    assert_eq!(refused("en-US-x-twain"), "x-twain");
    assert_eq!(refused("x-ours"), "x-ours");
    assert_eq!(refused("en-GB-oed"), "en-GB-oed");
}

#[test]
fn an_underscored_name_holds_every_tag() {
    assert_eq!(spell(Spelling::Underscored, "x-klingon"), "x_klingon");
    assert_eq!(spell(Spelling::Underscored, "i-klingon"), "i_klingon");
    assert_eq!(
        spell(Spelling::Underscored, "de-1996-u-co-phonebk"),
        "de_1996_u_co_phonebk"
    );
    assert_eq!(
        read(Spelling::Underscored, "ZH_hant_tw", "zh_Hant_TW"),
        "zh-Hant-TW"
    );
    assert_eq!(part(Spelling::Underscored.read("pt_BR-x")), "BR-x");
    assert_eq!(kind(Spelling::Underscored.read("pt__BR")), "malformed");
}

#[test]
fn a_name_that_is_no_language_is_refused() {
    for spelling in EVERY {
        assert_eq!(kind(spelling.read("")), "malformed");
        assert_eq!(kind(spelling.read("auth.php")), "malformed");
    }
}

#[test]
fn a_long_text_is_refused_before_it_is_read() {
    let longest = format!("b+{}", "a".repeat(Tag::MOST_BYTES - 2));
    assert_eq!(kind(Spelling::Android.read(&longest)), "malformed");
    let long = format!("{longest}a");
    for spelling in EVERY {
        assert_eq!(spelling.read(&long), Err(TagError::TooLong));
    }
}

/// Every text of up to four characters from an alphabet that has each
/// separator of every system: none panics, and whatever is read is written
/// and read back as the same tag.
#[test]
fn whatever_is_read_comes_back() {
    let alphabet = ['a', 'B', 'r', 'c', '1', '_', '-', '+', '@', '.'];
    let mut texts = vec![String::new()];
    let mut longest = texts.clone();
    for _ in 0..4 {
        longest = longest
            .iter()
            .flat_map(|text| alphabet.map(|character| format!("{text}{character}")))
            .collect();
        texts.extend(longest.iter().cloned());
    }
    let mut read = 0;
    for text in &texts {
        for spelling in EVERY {
            let Ok(tag) = spelling.read(text) else {
                continue;
            };
            let written = spelling.write(&tag).unwrap();
            assert_eq!(spelling.read(&written), Ok(tag), "{spelling:?} {text}");
            read += 1;
        }
    }
    assert!(read > 100, "{read}");
}

/// Each tag of the shapes a system may hold, and of those it may not:
/// whatever is written is read back as the same tag.
#[test]
fn whatever_is_written_comes_back() {
    let languages = ["nl", "fil", "car", "abcde"];
    let rest = [
        "",
        "-Latn",
        "-Hant",
        "-BE",
        "-419",
        "-Cyrl-RS",
        "-1996",
        "-valencia",
        "-latin",
        "-ES-valencia",
        "-Latn-1996",
        "-1996-fonipa",
        "-u-ca-buddhist",
        "-x-ours",
        "-yue",
    ];
    let mut written = 0;
    for language in languages {
        for rest in rest {
            let Ok(tag) = format!("{language}{rest}").parse::<Tag>() else {
                continue;
            };
            for spelling in EVERY {
                if let Ok(text) = spelling.write(&tag) {
                    assert_eq!(spelling.read(&text), Ok(tag.clone()), "{text}");
                    written += 1;
                }
            }
        }
    }
    assert!(written > 60, "{written}");
}
