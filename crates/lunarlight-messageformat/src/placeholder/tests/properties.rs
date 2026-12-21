//! What holds of every message: a placeholder's bytes read back as that
//! placeholder, and any text is read or refused at a place.

use lunarlight_testkit::Seeded;

use super::super::*;

/// What a message of each syntax is made of: words, space, characters past
/// ASCII, what its syntax gives a meaning, and its placeholders.
const PIECES: [(Style, &[&str]); 12] = [
    (
        Style::Icu,
        &[
            "word ",
            " ",
            "é",
            "{name}",
            "{0}",
            "{n, number}",
            "{d, date, short}",
            "'{'",
            "''",
            "{n, plural, one {# x} other {# y}}",
            "{g, select, f {she} other {{name}}}",
        ],
    ),
    (
        Style::Mf2,
        &[
            "word ",
            " ",
            "é",
            "{$name}",
            "{$n :number}",
            "{#b}",
            "{/b}",
            "{#br/}",
            "{|lit|}",
            "\\{",
            "{$x :string @a}",
        ],
    ),
    (
        Style::Laravel,
        &[
            "word", " ", ":name", " :NAME", " :Name", "10:30", "::x", ":", "é", "_", "(:a)",
        ],
    ),
    (
        Style::Mustache,
        &[
            "word",
            " ",
            "{{name}}",
            "{{{raw}}}",
            "{{#s}}",
            "{{/s}}",
            "{{^s}}",
            "{{! c }}",
            "{{> p}}",
            "{",
            "}",
            "é",
        ],
    ),
    (
        Style::I18next,
        &[
            "word",
            " ",
            "{{name}}",
            "{{- raw}}",
            "{{v, number}}",
            "$t(key)",
            "$t(k, {\"a\": 1})",
            "{",
            "}",
            "(",
            ")",
            "é",
        ],
    ),
    (
        Style::VueI18n,
        &[
            "word",
            " ",
            "{name}",
            "{0}",
            "{ s }",
            "%{m}",
            "{'@'}",
            "@:key.x",
            "@.lower:k",
            ". ",
            "@",
            "|",
            "é",
            "@:{'k k'}",
        ],
    ),
    (
        Style::Printf,
        &[
            "word",
            " ",
            "%s",
            "%d",
            "%05.2f",
            "%%",
            "%lld",
            "%*d",
            "%<PRId64>",
            "%m",
            "é",
        ],
    ),
    (
        Style::Android,
        &[
            "word", " ", "%1$s", "%2$d", "%3$,.2f", "%%", "%n", "\\'", "\\\"", "\"", "\\u0025",
            "\\n", "  ", "%4$tY", "é",
        ],
    ),
    (
        Style::AndroidText,
        &[
            "word", " ", "%1$s", "%2$d", "%3$,.2f", "%%", "%n", "\\", "\"", "'", "\\u0025", "\n",
            "  ", "%4$tY", "é",
        ],
    ),
    (
        Style::Apple,
        &[
            "word",
            " ",
            "%@",
            "%d",
            "%lld",
            "%qd",
            "%#@files@",
            "%%",
            "%.2f",
            "é",
            "%s",
        ],
    ),
    (
        Style::PythonPercent,
        &[
            "word",
            " ",
            "%s",
            "%d",
            "%5.2f",
            "%%",
            "%r",
            "%*d",
            "%(a(b)c)s",
            "é",
        ],
    ),
    (
        Style::PythonBrace,
        &[
            "word",
            " ",
            "{}",
            "{name}",
            "{a.b[c]!r:>10}",
            "{{",
            "}}",
            "{x:{y}}",
            "{v:%Y}",
            "é",
        ],
    ),
];

/// The pieces of `style`.
fn pieces(style: Style) -> &'static [&'static str] {
    PIECES
        .iter()
        .find(|(each, _)| *each == style)
        .map_or(&[], |(_, pieces)| pieces)
}

/// A message of `style` made of up to twelve of its pieces.
fn message(style: Style, seeded: &mut Seeded) -> String {
    let pieces = pieces(style);
    let count = seeded.below(13);
    (0..count)
        .map(|_| pieces[seeded.below(pieces.len())])
        .collect()
}

/// Whether two placeholders refer to the same, a `Next` to any `Next`: a
/// placeholder read alone is the first in its order.
fn alike(one: &PlaceholderKind, other: &PlaceholderKind) -> bool {
    matches!(
        (one, other),
        (PlaceholderKind::Next(_), PlaceholderKind::Next(_))
    ) || one == other
}

/// Holds what is found in `text` to what the module says of it.
fn held(style: Style, text: &str, placeholders: &[Placeholder]) {
    let mut start = 0;
    let mut ends: Vec<usize> = Vec::new();
    for placeholder in placeholders {
        let span = placeholder.span.clone();
        assert!(
            span.start < span.end && span.end <= text.len(),
            "{text:?}: {span:?}"
        );
        assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
        assert!(span.start >= start, "{text:?}: out of order at {span:?}");
        start = span.start;
        // Each lies after the ones before it, or within one that holds it.
        ends.retain(|end| *end > span.start);
        assert!(
            ends.iter().all(|end| span.end <= *end),
            "{text:?}: {span:?} overlaps"
        );
        ends.push(span.end);
        let written = &text[span];
        // An ICU `#` means a number only within a plural, and a star of the
        // `printf` family is an argument only within its conversion.
        let star = matches!(style, Style::Printf | Style::Apple | Style::PythonPercent)
            && written.starts_with('*');
        if (style == Style::Icu && written == "#") || star {
            continue;
        }
        let again = style
            .find(written)
            .unwrap_or_else(|error| panic!("{written:?} of {text:?}: {error}"));
        let first = &again[0];
        assert_eq!(first.span, 0..written.len(), "{written:?} of {text:?}");
        assert!(
            alike(&first.kind, &placeholder.kind),
            "{written:?} of {text:?}"
        );
        assert_eq!(first.format, placeholder.format, "{written:?} of {text:?}");
        assert_eq!(
            first.conversion, placeholder.conversion,
            "{written:?} of {text:?}"
        );
    }
    assert_eq!(compare(placeholders, placeholders), Vec::new(), "{text:?}");
}

/// Holds a refusal of `text` to its place.
fn placed(text: &str, error: &PlaceholderError) {
    let span = error.span();
    assert!(
        span.start <= span.end && span.end <= text.len(),
        "{text:?}: {span:?}"
    );
    assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
    assert!(!error.kind().is_empty() && !error.to_string().is_empty());
}

#[test]
fn a_placeholder_reads_back_as_itself_from_its_own_bytes() {
    let mut seeded = Seeded::new(17);
    for style in Style::ALL {
        let mut read = 0_usize;
        for _ in 0..2000 {
            let text = message(style, &mut seeded);
            match style.find(&text) {
                Ok(placeholders) => {
                    read += usize::from(!placeholders.is_empty());
                    held(style, &text, &placeholders);
                }
                Err(error) => placed(&text, &error),
            }
        }
        assert!(
            read > 200,
            "{style:?} read only {read} messages with placeholders"
        );
    }
}

#[test]
fn any_text_is_read_or_refused_at_a_place() {
    const CHARACTERS: [&str; 24] = [
        "%", "{", "}", ":", "@", "$", "#", "!", "(", ")", "[", "]", ".", "'", "\"", "\\", "u", "0",
        "1", "s", "a", " ", "é", "€",
    ];
    let mut seeded = Seeded::new(29);
    for _ in 0..20_000 {
        let length = seeded.below(16);
        let text: String = (0..length)
            .map(|_| CHARACTERS[seeded.below(CHARACTERS.len())])
            .collect();
        for style in Style::ALL {
            match style.find(&text) {
                Ok(placeholders) => held(style, &text, &placeholders),
                Err(error) => placed(&text, &error),
            }
        }
    }
}

/// A resource whose escapes a caller has read says the same placeholders in
/// the text that gives, as [`Style::Android`] says of the resource itself:
/// only where each is written differs.
#[test]
fn android_reads_a_resource_as_the_text_it_makes() {
    const PIECES: [(&str, &str); 14] = [
        ("word ", "word "),
        ("%1$s", "%1$s"),
        ("%2$,.2f", "%2$,.2f"),
        ("%d", "%d"),
        ("%%", "%%"),
        ("%n", "%n"),
        ("%", "%"),
        ("\\\\", "\\"),
        ("\\\"", "\""),
        ("\\'", "'"),
        ("\\n", "\n"),
        ("\\u0025", "%"),
        ("\\u0031$", "1$"),
        ("é", "é"),
    ];
    let says = |placeholders: Vec<Placeholder>| -> Vec<_> {
        placeholders
            .into_iter()
            .map(|each| (each.kind, each.conversion))
            .collect()
    };
    let mut seeded = Seeded::new(31);
    let mut read = 0_usize;
    for _ in 0..5000 {
        let (mut resource, mut text) = (String::new(), String::new());
        for _ in 0..seeded.below(8) {
            let (escaped, plain) = PIECES[seeded.below(PIECES.len())];
            resource.push_str(escaped);
            text.push_str(plain);
        }
        let one = android(&resource).map(says).map_err(|error| error.kind());
        let other = android_text(&text).map(says).map_err(|error| error.kind());
        read += usize::from(one.as_ref().is_ok_and(|found| !found.is_empty()));
        assert_eq!(one, other, "{resource:?} as {text:?}");
    }
    assert!(read > 500, "only {read} texts had placeholders");
}
