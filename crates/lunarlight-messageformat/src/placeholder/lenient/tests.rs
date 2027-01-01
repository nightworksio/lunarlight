use lunarlight_testkit::Seeded;

use super::*;
use crate::placeholder::{PlaceholderKind, lenient};

/// Each mark of `text`, written as its bytes and what it is.
fn marks(text: &str) -> Vec<String> {
    lenient(text)
        .iter()
        .map(|mark| {
            let written = &text[mark.span().clone()];
            match mark {
                Mark::Placeholder { style, placeholder } => {
                    format!("{written} {} {:?}", style.name(), placeholder.kind)
                }
                Mark::Tag(tag) => format!("{written} {} {}", tag.kind.name(), tag.name),
            }
        })
        .collect()
}

#[test]
fn every_syntax_is_read_and_the_first_of_one_span_stands() {
    assert_eq!(
        marks("Hi :name, {{count}} {0} %s and %1$d, @:greeting <b>now</b>"),
        [
            ":name laravel Named(\"name\")",
            "{{count}} mustache Named(\"count\")",
            "{0} icu Positional(0)",
            "%s printf Next(1)",
            // printf refuses to mix the two, and Android reads the second.
            "%1$d android Positional(1)",
            "@:greeting vue_i18n Linked(\"greeting\")",
            "<b> open b",
            "</b> close b",
        ]
    );
    assert_eq!(lenient("").len(), 0);
    assert_eq!(lenient("plain words, 10:30 and a < b > c").len(), 0);
}

#[test]
fn what_starts_first_stands_and_then_the_longest() {
    // ICU's plural holds what each of its variants says.
    assert_eq!(
        marks("{n, plural, one {# :x} other {{name}}}!"),
        ["{n, plural, one {# :x} other {{name}}} icu Named(\"n\")"]
    );
    // A tag holds what its attributes say.
    assert_eq!(
        marks("<a href=\"{url}\">x</a>"),
        ["<a href=\"{url}\"> open a", "</a> close a"]
    );
    // Mustache's three braces are one, where i18next reads two.
    assert_eq!(marks("{{{x}}}"), ["{{{x}}} mustache Named(\"x\")"]);
    // Python's `{}` is its own where ICU reads nothing.
    assert_eq!(
        marks("{} {:>5}"),
        ["{} python_brace Next(0)", "{:>5} python_brace Next(1)"]
    );
}

/// Where each placeholder `style` reads in `text`, leniently, starts and
/// ends.
fn spans(style: Style, text: &str) -> Vec<(usize, usize)> {
    let found = leniently(style, text).into_iter();
    found
        .map(|placeholder| (placeholder.span.start, placeholder.span.end))
        .collect()
}

#[test]
fn a_syntax_that_refuses_reads_before_and_after_the_place() {
    // ICU refuses the brace nothing closes at the end of the text, and
    // reads `{name}` before the brace.
    assert_eq!(spans(Style::Icu, "Hi {name}, {"), [(3, 9)]);
    assert_eq!(spans(Style::Icu, "{a}{"), [(0, 3)]);
    // And what is after a broken one, from the character after the place.
    assert_eq!(spans(Style::Icu, "{a b} and {c}"), [(10, 13)]);
    assert_eq!(spans(Style::Mf2, "} {$x}"), [(2, 6)]);
    assert_eq!(spans(Style::PythonBrace, "{a} {"), [(0, 3)]);
    assert_eq!(spans(Style::PythonBrace, "}{a}"), [(1, 4)]);
    // What refuses at its end and opens no brace has nothing to read.
    assert_eq!(spans(Style::Mf2, "a \\"), []);
    // A refusal at the end of a text with no brace leaves nothing to read.
    assert_eq!(spans(Style::Mf2, ".input"), []);
    assert_eq!(marks("Hi {name}, {"), ["{name} icu Named(\"name\")"]);
}

#[test]
fn a_syntax_reads_no_more_once_it_has_refused_as_often_as_the_bound() {
    // Python refuses each `}` that closes nothing, once each: up to the
    // bound, it reads on past them.
    let few = format!("{}{{x}}", "} ".repeat(MOST_REFUSALS));
    assert_eq!(spans(Style::PythonBrace, &few).len(), 1);
    let many = format!("{}{{x}}", "} ".repeat(MOST_REFUSALS + 1));
    assert_eq!(spans(Style::PythonBrace, &many), []);
}

#[test]
fn only_the_first_bytes_of_a_long_text_are_read() {
    let mut text = "é".repeat(MOST_BYTES / 2 - 1);
    text.push_str("x{a}");
    assert!(text.len() > MOST_BYTES);
    assert_eq!(lenient(&text).len(), 0);
    let mut text = "é".repeat(MOST_BYTES / 2 - 3);
    text.push_str("{a}é");
    assert_eq!(lenient(&text).len(), 1);
}

#[test]
fn tags_open_close_and_stand_alone() {
    assert_eq!(
        marks("<b>x</b> <br/> <br /> <img src=\"a.png\" /> <p class=\"x\"> </p > <1>y</1> <2/>"),
        [
            "<b> open b",
            "</b> close b",
            "<br/> standalone br",
            "<br /> standalone br",
            "<img src=\"a.png\" /> standalone img",
            "<p class=\"x\"> open p",
            "</p > close p",
            "<1> open 1",
            "</1> close 1",
            "<2/> standalone 2",
        ]
    );
    assert_eq!(
        marks("<my-tag.x:y_z>"),
        ["<my-tag.x:y_z> open my-tag.x:y_z"]
    );
    assert_eq!(marks("<b\n>"), ["<b\n> open b"]);
}

#[test]
fn what_is_no_tag_is_text() {
    for text in [
        "a < b", "a <b", "<", "</", "<>", "</>", "<-b>", "<1 x>", "<1 x/>", "<b/x/>", "<1/x/>",
        "<1x>", "<1-a>", "<b\"x>", "<b~>", "</1/>", "</b x>", "<b/x>", "<b=x>", "<é>", "<3 you",
    ] {
        let found = lenient(text);
        assert!(
            found.iter().all(|mark| !matches!(mark, Mark::Tag(_))),
            "{text}: {found:?}"
        );
    }
    // A `<` that starts no tag leaves the next one to be read.
    assert_eq!(marks("<<b>"), ["<b> open b"]);
    assert_eq!(marks("<b<i>"), ["<i> open i"]);
    assert_eq!(marks("< <b>"), ["<b> open b"]);
}

#[test]
fn a_mark_says_its_span() {
    let found = lenient("<i>:x");
    let spans: Vec<Span> = found.iter().map(|mark| mark.span().clone()).collect();
    assert_eq!(spans, [0..3, 3..5]);
    let Some(Mark::Placeholder { placeholder, .. }) = found.get(1) else {
        panic!("{found:?}");
    };
    assert_eq!(placeholder.kind, PlaceholderKind::Named("x".to_owned()));
}

#[test]
fn marks_are_in_order_apart_and_each_reads_back() {
    let pieces = [
        "word ", " ", "é", "{", "}", "{{", "}}", "{a}", "{{b}}", "%", "%s", "%1$d", ":c", "@:d",
        "<", ">", "<b>", "</b>", "<br/>", "$t(e)", "{$f}", "'", "\\", "#", ",", "(", ")",
    ];
    let mut seeded = Seeded::new(0x1e41_e417);
    for _ in 0..2000 {
        let text: String = (0..24)
            .map(|_| pieces[seeded.below(pieces.len())])
            .collect();
        let found = lenient(&text);
        let mut end = 0;
        for mark in &found {
            let span = mark.span().clone();
            assert!(
                span.start >= end && span.start < span.end,
                "{text:?}: {found:?}"
            );
            assert!(text.get(span.clone()).is_some(), "{text:?}: {found:?}");
            end = span.end;
            if let Mark::Placeholder { style, .. } = mark {
                // What a syntax reads at a span it reads there again.
                let alone = style.find(&text[span.clone()]);
                assert!(
                    alone.is_ok_and(|read| !read.is_empty()),
                    "{text:?}: {mark:?}"
                );
            }
        }
    }
}

#[test]
fn the_work_is_in_proportion_to_the_text() {
    // Texts that each syntax refuses at every place it can, as long as a
    // text may be: each is read in a moment, where a reading that started
    // again after each refusal would take minutes.
    for piece in [
        "{", "{{", "%", "<a ", "$t(", "@:", "{a b ", "{$", "'{", "(", "%(",
    ] {
        let text = piece.repeat(MOST_BYTES / piece.len());
        assert!(lenient(&text).len() <= text.len(), "{piece}");
    }
}
