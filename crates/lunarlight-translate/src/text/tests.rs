use super::*;

fn tag(text: &str) -> Tag {
    text.parse::<Tag>().unwrap()
}

#[test]
fn a_text_is_its_pieces_in_order() {
    let text = Text::new().translate("Hi ").keep("{n}").translate("!");
    assert_eq!(
        text.pieces(),
        [
            Piece::Translate("Hi ".to_owned()),
            Piece::Keep("{n}".to_owned()),
            Piece::Translate("!".to_owned())
        ]
    );
    assert_eq!(text.kept().collect::<Vec<_>>(), ["{n}"]);
    assert!(text.keeps());
    assert!(!Text::from("plain").keeps());
    assert_eq!(Text::from("a"), Text::from("a".to_owned()));
    assert_eq!(Text::default(), Text::new());
}

#[test]
fn every_formality_is_named_and_found_by_its_name() {
    for formality in Formality::ALL {
        assert_eq!(Formality::named(formality.name()), Some(formality));
    }
    assert_eq!(Formality::default(), Formality::Default);
    let required: Vec<_> = Formality::ALL
        .into_iter()
        .filter(|formality| formality.required())
        .collect();
    assert_eq!(required, [Formality::More, Formality::Less]);
    assert_eq!(
        Formality::nearest("prefer-more"),
        Some(Formality::PreferMore)
    );
}

#[test]
fn a_translation_holds_its_texts_languages_and_settings() {
    let translate = Translate::new(tag("de"))
        .unwrap()
        .from(tag("en"))
        .unwrap()
        .text("a")
        .texts(["b", "c"])
        .formality(Formality::PreferLess)
        .glossary("g_1-A")
        .unwrap()
        .context("menu");
    assert_eq!(translate.all_texts().len(), 3);
    assert_eq!(translate.target(), &tag("de"));
    assert_eq!(translate.source(), Some(&tag("en")));
    assert_eq!(translate.at_formality(), Formality::PreferLess);
    assert_eq!(translate.with_glossary(), Some("g_1-A"));
    assert_eq!(translate.in_context(), Some("menu"));
    let other = translate.with_texts(vec![Text::from("z")]);
    assert_eq!(other.all_texts(), [Text::from("z")]);
    assert_eq!(other.in_context(), Some("menu"));
    let bare = Translate::new(tag("fr")).unwrap();
    assert_eq!(
        (
            bare.source(),
            bare.with_glossary(),
            bare.in_context(),
            bare.at_formality()
        ),
        (None, None, None, Formality::Default)
    );
}

#[test]
fn a_tag_must_name_a_language() {
    assert_eq!(
        Translate::new(tag("x-private")).unwrap_err().reason(),
        Kind::BadLanguage
    );
    assert_eq!(
        Translate::new(tag("de"))
            .unwrap()
            .from(tag("x-private"))
            .unwrap_err()
            .reason(),
        Kind::BadLanguage
    );
}

#[test]
fn a_glossary_id_is_a_name_a_path_holds() {
    assert!(glossary_id("a"));
    assert!(glossary_id(&"a".repeat(MOST_NAME)));
    for id in ["", "a/b", "a b", "é", &"a".repeat(MOST_NAME + 1)] {
        assert!(!glossary_id(id), "{id}");
        assert_eq!(
            Translate::new(tag("de"))
                .unwrap()
                .glossary(id)
                .unwrap_err()
                .reason(),
            Kind::BadGlossary
        );
    }
}
