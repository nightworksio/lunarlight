use super::*;

fn said(rest: &str, attribute: bool) -> Option<(usize, String)> {
    reference(rest, attribute).map(|said| {
        let mut chars = String::from(said.first);
        chars.extend(said.second);
        (said.length, chars)
    })
}

#[test]
fn a_name_is_read_with_its_semicolon_or_as_one_of_the_few_without() {
    assert_eq!(said("&amp;", false), Some((5, "&".to_owned())));
    assert_eq!(said("&amp", false), Some((4, "&".to_owned())));
    assert_eq!(said("&nbsp;x", false), Some((6, "\u{a0}".to_owned())));
    assert_eq!(said("&hellip;", false), Some((8, "\u{2026}".to_owned())));
    // `hellip` is no name without its `;`.
    assert_eq!(said("&hellip", false), None);
    assert_eq!(said("&notit;", false), Some((4, "\u{ac}".to_owned())));
    assert_eq!(said("&notin;", false), Some((7, "\u{2209}".to_owned())));
    assert_eq!(said("&AMP;", false), Some((5, "&".to_owned())));
    assert_eq!(said("&Amp;", false), None);
    assert_eq!(
        said("&CounterClockwiseContourIntegral;", false),
        Some((33, "\u{2233}".to_owned()))
    );
    assert_eq!(said("&CounterClockwiseContourIntegralX;", false), None);
    // However many letters follow, the legacy name is found in the first.
    let long = format!("&amp{};", "x".repeat(40));
    assert_eq!(said(&long, false), Some((4, "&".to_owned())));
    assert_eq!(said(&long, true), None);
    assert_eq!(said("&bne;", false), Some((5, "=\u{20e5}".to_owned())));
    for text in [
        "&", "&;", "& x", "&foo;", "&#", "&#;", "&#x", "&#x;", "&#xg", "&\u{e9};",
    ] {
        assert_eq!(said(text, false), None, "{text}");
    }
}

#[test]
fn in_a_value_a_name_without_its_semicolon_before_a_letter_or_equals_is_text() {
    assert_eq!(said("&copy=2", true), None);
    assert_eq!(said("&copyx", true), None);
    assert_eq!(said("&copy9", true), None);
    assert_eq!(said("&copy 2", true), Some((5, "\u{a9}".to_owned())));
    assert_eq!(said("&copy", true), Some((5, "\u{a9}".to_owned())));
    assert_eq!(said("&copy;=2", true), Some((6, "\u{a9}".to_owned())));
    assert_eq!(said("&copy=2", false), Some((5, "\u{a9}".to_owned())));
}

#[test]
fn a_number_names_a_character_as_a_browser_reads_it() {
    let cases = [
        ("&#65;", 5, '\u{41}'),
        ("&#65", 4, '\u{41}'),
        ("&#x41;", 6, '\u{41}'),
        ("&#X41", 5, '\u{41}'),
        ("&#xfF;", 6, '\u{ff}'),
        ("&#0;", 4, '\u{fffd}'),
        ("&#xD800;", 8, '\u{fffd}'),
        ("&#x10FFFF;", 10, '\u{10ffff}'),
        ("&#x110000;", 10, '\u{fffd}'),
        ("&#99999999999999999999;", 23, '\u{fffd}'),
        ("&#128;", 6, '\u{20ac}'),
        ("&#x9F;", 6, '\u{178}'),
        ("&#x81;", 6, '\u{81}'),
        ("&#13;", 5, '\r'),
        ("&#1a", 3, '\u{1}'),
    ];
    for (text, length, char) in cases {
        assert_eq!(
            said(text, false),
            Some((length, char.to_string())),
            "{text}"
        );
    }
    // From 128 to 159, Windows-1252, whose five gaps stand for themselves.
    let windows = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8D}Ž\u{8F}\u{90}‘’“”•–—˜™š›œ\u{9D}žŸ";
    for (number, char) in (0x80..=0x9F).zip(windows.chars()) {
        assert_eq!(character(number), char, "{number:#x}");
    }
    assert_eq!(character(0x7F), '\u{7F}');
    assert_eq!(character(0xA0), '\u{A0}');
}
