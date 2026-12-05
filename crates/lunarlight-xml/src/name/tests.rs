use super::*;

#[test]
fn a_name_starts_with_a_letter_an_underscore_or_a_colon() {
    for name in ["a", "Z", "_", ":", "a1", "a-b.c", "ns2:Amt", "a\u{b7}"] {
        assert!(is_name(name), "{name}");
    }
    for name in [
        "", "1a", "-a", ".a", "a/", "a b", "a>", "a=", "a'", "a\"", "a&", "a;",
    ] {
        assert!(!is_name(name), "{name}");
    }
}

/// Each range is held at both of its ends and just past them, so a range
/// that is one character too wide or too narrow is seen.
#[test]
fn the_ranges_of_the_grammar_hold_at_their_ends() {
    let starting = [
        ('\u{c0}', '\u{d6}', '\u{bf}', '\u{d7}'),
        ('\u{d8}', '\u{f6}', '\u{d7}', '\u{f7}'),
        ('\u{f8}', '\u{2ff}', '\u{f7}', '\u{300}'),
        ('\u{370}', '\u{37d}', '\u{36f}', '\u{37e}'),
        ('\u{37f}', '\u{1fff}', '\u{37e}', '\u{2000}'),
        ('\u{200c}', '\u{200d}', '\u{200b}', '\u{200e}'),
        ('\u{2070}', '\u{218f}', '\u{206f}', '\u{2190}'),
        ('\u{2c00}', '\u{2fef}', '\u{2bff}', '\u{2ff0}'),
        ('\u{3001}', '\u{d7ff}', '\u{3000}', '\u{e000}'),
        ('\u{f900}', '\u{fdcf}', '\u{f8ff}', '\u{fdd0}'),
        ('\u{fdf0}', '\u{fffd}', '\u{fdef}', '\u{fffe}'),
        ('\u{10000}', '\u{effff}', '\u{ffff}', '\u{f0000}'),
    ];
    for (first, last, before, after) in starting {
        assert!(starts(first) && starts(last), "{first:?}..={last:?}");
        assert!(!starts(before) && !starts(after), "{before:?} {after:?}");
    }
    for inner in [
        '\u{b7}', '\u{300}', '\u{36f}', '\u{203f}', '\u{2040}', '0', '9',
    ] {
        assert!(!starts(inner) && continues(inner), "{inner:?}");
    }
    for outside in [
        '\u{b6}', '\u{b8}', '\u{203e}', '\u{2041}', '/', ' ', '\u{0}',
    ] {
        assert!(!continues(outside), "{outside:?}");
    }
}

#[test]
fn a_prefix_is_what_stands_before_the_first_colon() {
    assert_eq!(split("ns2:Amt"), (Some("ns2"), "Amt"));
    assert_eq!(split("Amt"), (None, "Amt"));
    assert_eq!(split("a:b:c"), (Some("a"), "b:c"));
}

#[test]
fn space_is_the_four_characters_xml_names() {
    for space in [' ', '\t', '\n', '\r'] {
        assert!(is_space(space));
    }
    for other in ['\u{a0}', '\u{2003}', '\u{b}', '\u{c}', 'a'] {
        assert!(!is_space(other));
    }
}
