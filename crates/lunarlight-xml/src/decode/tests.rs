use super::*;

const TEXT: Mode = Mode::Text(Entities::Refused);
const VALUE: Mode = Mode::Attribute(Entities::Refused);

fn said(raw: &str, mode: Mode) -> Result<String, Kind> {
    decode(raw, raw, 0, mode)
        .map(Cow::into_owned)
        .map_err(|error| error.reason())
}

#[test]
fn the_five_entities_and_numbered_characters_are_read() {
    let raw = "&lt;&gt;&amp;&apos;&quot;&#65;&#x263A;&#x10FFFF;&#0065;&#9;";
    assert_eq!(
        said(raw, TEXT).as_deref(),
        Ok("<>&'\"A\u{263a}\u{10ffff}A\t")
    );
}

#[test]
fn a_line_s_end_is_read_as_a_newline() {
    assert_eq!(said("1\r\n2\r3\n4", TEXT).as_deref(), Ok("1\n2\n3\n4"));
    assert_eq!(literal("1\r\n2\r3"), "1\n2\n3");
    assert_eq!(literal("\r\r\n"), "\n\n");
    assert_eq!(said("\r", TEXT).as_deref(), Ok("\n"));
}

#[test]
fn in_a_value_space_written_as_it_is_is_a_space() {
    assert_eq!(said("a\tb\nc\r\nd\re", VALUE).as_deref(), Ok("a b c d e"));
    assert_eq!(said("&#9;&#10;&#13;&#32;", VALUE).as_deref(), Ok("\t\n\r "));
}

#[test]
fn inside_cdata_an_ampersand_is_itself() {
    assert_eq!(literal("&amp;&nbsp;&"), "&amp;&nbsp;&");
}

#[test]
fn text_that_says_only_itself_is_borrowed() {
    for (raw, mode) in [("a b", TEXT), ("a\nb", TEXT), ("a b", VALUE)] {
        assert!(
            matches!(decode(raw, raw, 0, mode), Ok(Cow::Borrowed(_))),
            "{raw:?} {mode:?}"
        );
    }
    for (raw, mode) in [
        ("a&amp;b", TEXT),
        ("a\rb", TEXT),
        ("a&amp;b", VALUE),
        ("a\rb", VALUE),
        ("a\nb", VALUE),
        ("a\tb", VALUE),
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
        assert_eq!(said(raw, TEXT), Err(Kind::Entity), "{raw}");
        assert_eq!(said(raw, VALUE), Err(Kind::Entity), "{raw}");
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
        assert_eq!(said(raw, TEXT), Err(Kind::Character), "{raw}");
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
        assert!(said(raw, TEXT).is_ok(), "{raw}");
    }
}

#[test]
fn a_reference_without_its_end_or_its_name_is_malformed() {
    for raw in [
        "&", "&amp", "&amp x;", "& ;", "&;", "&1;", "&a#b;", "&-a;", "a & b", "&#+65;", "&#x+41;",
    ] {
        assert_eq!(said(raw, TEXT), Err(Kind::Syntax), "{raw}");
    }
}

#[test]
fn an_error_is_where_its_reference_starts() {
    let text = "<a>\nx &nbsp;</a>";
    let error = decode(text, "\nx &nbsp;", 3, TEXT).map(Cow::into_owned);
    let error = error.expect_err("it names an entity");
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::Entity, 6, 2)
    );
}

/// The characters are taken eight at most, so an iterator that never ends
/// fails rather than filling the memory.
#[test]
fn each_character_is_given_with_the_bytes_that_say_it() {
    let chars: Vec<_> = Chars::new("a&amp;\r\n\u{e9}", 10, TEXT).take(8).collect();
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
    let value: Vec<_> = Chars::new("\t&#9;", 0, VALUE).take(8).collect();
    assert_eq!(value, [(0..1, ' '), (1..5, '\t')]);
    assert_eq!(Chars::new("", 0, TEXT).next(), None);
    // What could not be read ends the characters, though a document never
    // hands such a text out.
    assert_eq!(Chars::new("&x;", 0, TEXT).take(8).count(), 0);
}

fn said_with(raw: &str, entities: Entities) -> [Result<String, Kind>; 2] {
    [Mode::Text(entities), Mode::Attribute(entities)].map(|mode| said(raw, mode))
}

#[test]
fn a_kept_entity_says_what_it_is_written_in() {
    for raw in [
        "&nbsp;",
        "&bank;",
        "&a:b;",
        "&LT;",
        "a &hellip; b",
        "&x;&y;",
    ] {
        for answer in said_with(raw, Entities::Kept) {
            assert_eq!(answer.as_deref(), Ok(raw), "{raw}");
        }
    }
    for answer in said_with("&amp;&nbsp;&#65;", Entities::Kept) {
        assert_eq!(answer.as_deref(), Ok("&&nbsp;A"));
    }
}

#[cfg(feature = "html")]
#[test]
fn an_entity_html_names_says_what_it_says_there_and_any_other_is_kept() {
    let long = format!("&{};", "a".repeat(40));
    for (raw, read) in [
        ("&hellip;", "\u{2026}"),
        ("&nbsp;", "\u{a0}"),
        ("&LT;&amp;", "<&"),
        ("&NotEqualTilde;", "\u{2242}\u{338}"),
        ("&Tab;", "\t"),
        ("&bank;", "&bank;"),
        ("&notit;", "&notit;"),
        ("&ampx;", "&ampx;"),
        ("&not-a;", "&not-a;"),
        ("&a:b;", "&a:b;"),
        ("&Hellip;", "&Hellip;"),
        (long.as_str(), long.as_str()),
    ] {
        for answer in said_with(raw, Entities::Html) {
            assert_eq!(answer.as_deref(), Ok(read), "{raw}");
        }
    }
}

/// Only a reference to an entity is let through: what is no reference, and
/// a number XML does not allow, are refused as they always are.
#[test]
fn what_entities_let_through_is_a_named_reference_alone() {
    let through = [
        Entities::Kept,
        #[cfg(feature = "html")]
        Entities::Html,
    ];
    for entities in through {
        for (raw, kind) in [
            ("&", Kind::Syntax),
            ("&nbsp", Kind::Syntax),
            ("& ;", Kind::Syntax),
            ("&1;", Kind::Syntax),
            ("&#0;", Kind::Character),
            ("&#xZZ;", Kind::Character),
        ] {
            for answer in said_with(raw, entities) {
                assert_eq!(answer, Err(kind), "{raw} {entities:?}");
            }
        }
    }
    for answer in said_with("&nbsp;", Entities::Refused) {
        assert_eq!(answer, Err(Kind::Entity));
    }
}

#[test]
fn a_kept_entity_is_given_with_the_bytes_that_say_it() {
    let chars =
        |raw, entities| -> Vec<_> { Chars::new(raw, 4, Mode::Text(entities)).take(8).collect() };
    assert_eq!(
        chars("&x;a", Entities::Kept),
        [(4..5, '&'), (5..6, 'x'), (6..7, ';'), (7..8, 'a')]
    );
}

#[cfg(feature = "html")]
#[test]
fn an_html_entity_is_given_with_the_bytes_that_say_it() {
    let chars =
        |raw, entities| -> Vec<_> { Chars::new(raw, 4, Mode::Text(entities)).take(8).collect() };
    assert_eq!(
        chars("&hellip;&x;", Entities::Html),
        [
            (4..12, '\u{2026}'),
            (12..13, '&'),
            (13..14, 'x'),
            (14..15, ';')
        ]
    );
    assert_eq!(
        chars("&NotEqualTilde;", Entities::Html),
        [(4..19, '\u{2242}'), (19..19, '\u{338}')]
    );
    let value: Vec<_> = Chars::new("&nbsp;\t", 0, Mode::Attribute(Entities::Html))
        .take(8)
        .collect();
    assert_eq!(value, [(0..6, '\u{a0}'), (6..7, ' ')]);
}
