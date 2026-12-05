use super::*;

fn said(raw: &str, mode: Mode) -> Result<String, Kind> {
    decode(raw, raw, 0, mode)
        .map(Cow::into_owned)
        .map_err(|error| error.kind())
}

#[test]
fn the_five_entities_and_numbered_characters_are_read() {
    let raw = "&lt;&gt;&amp;&apos;&quot;&#65;&#x263A;&#x10FFFF;&#0065;&#9;";
    assert_eq!(
        said(raw, Mode::Text).as_deref(),
        Ok("<>&'\"A\u{263a}\u{10ffff}A\t")
    );
}

#[test]
fn a_line_s_end_is_read_as_a_newline() {
    assert_eq!(
        said("1\r\n2\r3\n4", Mode::Text).as_deref(),
        Ok("1\n2\n3\n4")
    );
    assert_eq!(literal("1\r\n2\r3"), "1\n2\n3");
    assert_eq!(literal("\r\r\n"), "\n\n");
    assert_eq!(said("\r", Mode::Text).as_deref(), Ok("\n"));
}

#[test]
fn in_a_value_space_written_as_it_is_is_a_space() {
    assert_eq!(
        said("a\tb\nc\r\nd\re", Mode::Attribute).as_deref(),
        Ok("a b c d e")
    );
    assert_eq!(
        said("&#9;&#10;&#13;&#32;", Mode::Attribute).as_deref(),
        Ok("\t\n\r ")
    );
}

#[test]
fn inside_cdata_an_ampersand_is_itself() {
    assert_eq!(literal("&amp;&nbsp;&"), "&amp;&nbsp;&");
}

#[test]
fn text_that_says_only_itself_is_borrowed() {
    for (raw, mode) in [
        ("a b", Mode::Text),
        ("a\nb", Mode::Text),
        ("a b", Mode::Attribute),
    ] {
        assert!(
            matches!(decode(raw, raw, 0, mode), Ok(Cow::Borrowed(_))),
            "{raw:?} {mode:?}"
        );
    }
    for (raw, mode) in [
        ("a&amp;b", Mode::Text),
        ("a\rb", Mode::Text),
        ("a&amp;b", Mode::Attribute),
        ("a\rb", Mode::Attribute),
        ("a\nb", Mode::Attribute),
        ("a\tb", Mode::Attribute),
    ] {
        assert!(
            matches!(decode(raw, raw, 0, mode), Ok(Cow::Owned(_))),
            "{raw:?} {mode:?}"
        );
    }
}

#[test]
fn cdata_that_has_no_carriage_return_is_borrowed() {
    for raw in ["a&b", "a\nb", ""] {
        assert!(matches!(literal(raw), Cow::Borrowed(_)), "{raw:?}");
    }
    assert!(matches!(literal("a\rb"), Cow::Owned(_)));
}

#[test]
fn an_entity_a_document_would_have_to_declare_is_refused() {
    for raw in ["&nbsp;", "&bank;", "&a:b;", "&LT;"] {
        assert_eq!(said(raw, Mode::Text), Err(Kind::Entity), "{raw}");
        assert_eq!(said(raw, Mode::Attribute), Err(Kind::Entity), "{raw}");
    }
}

#[test]
fn a_reference_that_names_no_allowed_character_is_refused() {
    for raw in [
        "&#0;",
        "&#x0;",
        "&#8;",
        "&#xB;",
        "&#x1F;",
        "&#xD800;",
        "&#xFFFE;",
        "&#xFFFF;",
        "&#x110000;",
        "&#99999999999;",
        "&#xZZ;",
        "&#X41;",
        "&#x;",
        "&#;",
        "&#6a;",
    ] {
        assert_eq!(said(raw, Mode::Text), Err(Kind::Character), "{raw}");
    }
    for raw in [
        "&#xD7FF;",
        "&#xE000;",
        "&#xFFFD;",
        "&#x10000;",
        "&#x20;",
        "&#xA;",
        "&#xD;",
    ] {
        assert!(said(raw, Mode::Text).is_ok(), "{raw}");
    }
}

#[test]
fn a_reference_without_its_end_or_its_name_is_malformed() {
    for raw in [
        "&", "&amp", "&amp x;", "& ;", "&;", "&1;", "&a#b;", "&-a;", "a & b", "&#+65;", "&#x+41;",
    ] {
        assert_eq!(said(raw, Mode::Text), Err(Kind::Syntax), "{raw}");
    }
}

#[test]
fn an_error_is_where_its_reference_starts() {
    let text = "<a>\nx &nbsp;</a>";
    let error = decode(text, "\nx &nbsp;", 3, Mode::Text).map(Cow::into_owned);
    let error = error.expect_err("it names an entity");
    assert_eq!(
        (error.kind(), error.at(), error.line()),
        (Kind::Entity, 6, 2)
    );
}

/// The characters are taken eight at most, so an iterator that never ends
/// fails rather than filling the memory.
#[test]
fn each_character_is_given_with_the_bytes_that_say_it() {
    let chars: Vec<_> = Chars::new("a&amp;\r\n\u{e9}", 10, Mode::Text)
        .take(8)
        .collect();
    assert_eq!(
        chars,
        [
            (10..11, 'a'),
            (11..16, '&'),
            (16..18, '\n'),
            (18..20, '\u{e9}')
        ]
    );
    let literal: Vec<_> = Chars::new("&\r", 0, Mode::Literal).take(8).collect();
    assert_eq!(literal, [(0..1, '&'), (1..2, '\n')]);
    let value: Vec<_> = Chars::new("\t&#9;", 0, Mode::Attribute).take(8).collect();
    assert_eq!(value, [(0..1, ' '), (1..5, '\t')]);
    assert_eq!(Chars::new("", 0, Mode::Text).next(), None);
    // What could not be read ends the characters, though a document never
    // hands such a text out.
    assert_eq!(Chars::new("&x;", 0, Mode::Text).take(8).count(), 0);
}
