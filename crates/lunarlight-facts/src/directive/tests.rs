//! Directives put on the facts they cover.

use lunarlight_directive::{Form, Nothing};

use super::*;

/// What each directive for `lint` in `source` covers, and the fact it is
/// on, read by `read`.
fn directed(read: fn(&str) -> Facts, source: &str) -> Vec<(usize, Form, Covers, Option<Fact>)> {
    let facts = read(source);
    facts
        .directives(source, "lint")
        .into_iter()
        .map(|found| (found.comment, found.directive.form, found.covers, found.on))
        .collect()
}

/// The lines from `first` to `last`, of a directive that tells no rule.
fn lines(first: usize, last: usize) -> Covers {
    Covers::Lines {
        first,
        last,
        rules: Vec::new(),
    }
}

#[test]
fn each_directive_covers_its_lines_and_is_on_their_first_fact() {
    let source = "<?php\n/* lint-disable */\nfunction f() { return g('a'); } // lint-ignore\n/*\n * lint-ignore-next-line x\n */\nh();\n// lint-enable\n// lint-ignore-file\n// lint-ignore-next-line";
    assert_eq!(
        directed(crate::php::read, source),
        [
            (0, Form::Disable, lines(2, 8), None),
            (1, Form::Ignore, lines(3, 3), Some(Fact::Declaration(0))),
            (
                2,
                Form::IgnoreNextLine,
                Covers::Lines {
                    first: 7,
                    last: 7,
                    rules: vec![("x".to_owned(), 7)],
                },
                Some(Fact::Call(1))
            ),
            (3, Form::Enable, Covers::Ends(vec![(0, None)]), None),
            (4, Form::IgnoreFile, Covers::File, None),
            (
                5,
                Form::IgnoreNextLine,
                Covers::Nothing(Nothing::PastTheEnd),
                None
            ),
        ]
    );
}

#[test]
fn a_comment_after_code_covers_its_own_line() {
    let source = "<?php f(); // lint-disable\ng();\n  // lint-ignore\ng();\n";
    assert_eq!(
        directed(crate::php::read, source),
        [
            (
                0,
                Form::Disable,
                Covers::Unclosed {
                    first: 1,
                    rules: Vec::new(),
                },
                Some(Fact::Call(0))
            ),
            (1, Form::Ignore, lines(4, 4), Some(Fact::Call(2))),
        ]
    );
}

#[test]
fn the_outermost_fact_on_a_line_is_the_one_a_directive_is_on() {
    let source = "<?php\n// lint-ignore-next-line\n'a' . f(1)->g('b');\n";
    let facts = crate::php::read(source);
    let found = facts.directives(source, "lint");
    let Some(Fact::Literal(literal)) = found[0].on else {
        panic!("{:?}", found[0].on);
    };
    assert_eq!(facts.strings[literal].at.text(source), Some("'a'"));
    let source = "<?php\n// lint-ignore-next-line\nf(1)->g('b');\n";
    let facts = crate::php::read(source);
    let found = facts.directives(source, "lint");
    let Some(Fact::Call(call)) = found[0].on else {
        panic!("{:?}", found[0].on);
    };
    assert_eq!(facts.calls[call].at.text(source), Some("f(1)->g('b')"));
}

#[test]
fn a_template_comment_is_one_too() {
    let source = "{{-- lint-ignore-next-line --}}\n<p>{{ f() }}</p>\n<!-- lint-ignore -->";
    assert_eq!(
        directed(crate::blade::read, source),
        [
            (0, Form::IgnoreNextLine, lines(2, 2), Some(Fact::Call(0))),
            (1, Form::Ignore, Covers::Nothing(Nothing::PastTheEnd), None),
        ]
    );
}

#[test]
fn every_list_of_facts_is_looked_at() {
    let source = "<?php\n// lint-ignore-next-line\nuse A\\B;\n#[C] function k() {}\n// lint-ignore-next-line\n$d = 1;\n// lint-ignore-next-line\nthrow $e;\n";
    let found: Vec<_> = directed(crate::php::read, source)
        .into_iter()
        .map(|(.., on)| on)
        .collect();
    assert_eq!(
        found,
        [
            Some(Fact::Import(0)),
            Some(Fact::Binding(0)),
            Some(Fact::Exit(0)),
        ]
    );
    // An attribute on a line of its own, below the line its declaration
    // starts on.
    let source = "<?php\n#[B]\n// lint-ignore-next-line\n#[A]\nfunction k() {}\n";
    assert_eq!(
        directed(crate::php::read, source),
        [(
            0,
            Form::IgnoreNextLine,
            lines(4, 4),
            Some(Fact::Attribute(1))
        )]
    );
}

#[test]
fn a_comment_in_braces_alone_on_its_line_covers_the_next() {
    let read = |source: &str| crate::script::read(source, crate::script::Dialect::Tsx);
    let source = "const a = (\n  <div>\n    {/* lint-ignore-next-line */}\n    {t('a')}\n    {t('b')} {/* lint-ignore */}\n    { /* lint-ignore */ } <b />\n  </div>\n);\n";
    let found = directed(read, source);
    let covers: Vec<_> = found
        .iter()
        .map(|(comment, form, covers, _)| (*comment, *form, covers.clone()))
        .collect();
    assert_eq!(
        covers,
        [
            (0, Form::IgnoreNextLine, lines(4, 4)),
            (1, Form::Ignore, lines(5, 5)),
            (2, Form::Ignore, lines(6, 6)),
        ]
    );
    let facts = read(source);
    let Some(Fact::Call(call)) = found[0].3 else {
        panic!("{:?}", found[0].3);
    };
    assert_eq!(facts.calls[call].at.text(source), Some("t('a')"));
}

#[test]
fn braces_are_a_comment_s_own_only_where_they_are_all_its_line_holds() {
    assert!(braced("  {", " }\n"));
    assert!(braced("{", "}"));
    assert!(!braced("{", "} <b />"));
    assert!(!braced("a {", "}"));
    assert!(!braced("", "}"));
    assert!(!braced("{", ""));
}
