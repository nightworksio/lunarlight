//! What `compare` finds between a source and its translation.

use super::*;

/// What `compare` finds, each as its kind, what it refers to and the text
/// of its place in the message it is in.
fn mismatches(style: Style, source: &str, translation: &str) -> Vec<String> {
    let asked = style.find(source).unwrap();
    let given = style.find(translation).unwrap();
    compare(&asked, &given)
        .iter()
        .map(|mismatch| {
            let text = if mismatch.kind == MismatchKind::Missing {
                source
            } else {
                translation
            };
            format!(
                "{} {:?} {}",
                mismatch.kind.name(),
                mismatch.placeholder,
                &text[mismatch.span.clone()]
            )
        })
        .collect()
}

#[test]
fn a_translation_keeps_its_sources_arguments_in_any_order() {
    assert_eq!(
        mismatches(Style::Printf, "%s has %d", "%2$d van %1$s"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::PythonBrace, "{} {}", "{1} {0}"),
        Vec::<String>::new()
    );
    // A size that says nothing of its conversion is no other conversion.
    assert_eq!(
        mismatches(Style::Printf, "%p %C %S", "%lp %lC %hS"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%s", "%ls"),
        ["other_conversion Positional(1) %ls"]
    );
    // A star's argument is one of its own, which a translation may place.
    assert_eq!(
        mismatches(Style::Printf, "%*d %s", "%3$s %2$*1$d"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%.*f", "%2$.*1$f"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%*d", "%d"),
        ["missing Positional(2) %*d"]
    );
    assert_eq!(
        mismatches(Style::Printf, "%*d", "%d %d"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(
            Style::Mf2,
            ".local $x = {$count :number} {{{$x}}}",
            "{$count :number}"
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%s has %d", "%s heeft %s"),
        ["other_conversion Positional(2) %s"]
    );
    assert_eq!(
        mismatches(
            Style::Laravel,
            "You have :count invoice",
            "Je hebt :n factuur"
        ),
        ["missing Named(\"count\") :count", "unknown Named(\"n\") :n"]
    );
    assert_eq!(
        mismatches(Style::Laravel, ":name and :Name", ":NAME"),
        ["other_count Named(\"name\") :NAME"]
    );
    assert_eq!(
        mismatches(Style::Printf, "%1$s %2$s %3$s", "%3$s"),
        ["missing Positional(1) %1$s", "missing Positional(2) %2$s"]
    );
    assert_eq!(
        mismatches(Style::Mustache, "{{#a}}x{{/a}}", "{{a}}"),
        ["other_conversion Named(\"a\") {{a}}"]
    );
    assert_eq!(
        mismatches(Style::VueI18n, "@:name", "{name}"),
        [
            "missing Linked(\"name\") @:name",
            "unknown Named(\"name\") {name}"
        ]
    );
    assert_eq!(
        mismatches(Style::Mf2, "{#b}x{/b}", "{#b}x"),
        ["other_conversion Markup(\"b\") {#b}"]
    );
}
