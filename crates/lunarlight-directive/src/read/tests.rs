//! A directive, read form by form.

use super::*;

/// The form, the rules and the reason `text` holds for the tool `lint`.
fn of(text: &str) -> Option<(Form, Vec<String>, Option<String>)> {
    let directive = read(text, "lint")?;
    Some((directive.form, directive.rules, directive.reason))
}

/// `form` with `rules` and `reason`, as [`of`] answers.
fn said(
    form: Form,
    rules: &[&str],
    reason: Option<&str>,
) -> Option<(Form, Vec<String>, Option<String>)> {
    let rules = rules.iter().map(|rule| (*rule).to_owned()).collect();
    Some((form, rules, reason.map(str::to_owned)))
}

#[test]
fn each_form_is_read_by_its_name() {
    for (text, form) in [
        ("lint-ignore", Form::Ignore),
        ("lint-ignore-next-line", Form::IgnoreNextLine),
        ("lint-ignore-file", Form::IgnoreFile),
        ("lint-disable", Form::Disable),
        ("lint-enable", Form::Enable),
    ] {
        assert_eq!(of(text), said(form, &[], None), "{text}");
    }
}

#[test]
fn a_name_that_goes_on_is_no_directive() {
    for text in [
        "lint-ignored",
        "lint-ignore-next-lines",
        "lint-disabled",
        "lint-",
        "lint",
        "lintignore",
        "other-ignore",
        "a lint-ignore",
        "",
    ] {
        assert_eq!(of(text), None, "{text}");
    }
    assert_eq!(read("lint-ignore", ""), None);
    assert_eq!(read("-ignore", ""), None);
}

#[test]
fn the_rules_are_apart_by_commas_or_blanks() {
    assert_eq!(
        of(" lint-disable a,b  c ,, d\t"),
        said(Form::Disable, &["a", "b", "c", "d"], None)
    );
    assert_eq!(of("lint-ignore\ta"), said(Form::Ignore, &["a"], None));
}

#[test]
fn the_reason_is_after_two_dashes_apart() {
    assert_eq!(
        of("lint-ignore a -- it is  generated "),
        said(Form::Ignore, &["a"], Some("it is  generated"))
    );
    assert_eq!(
        of("lint-ignore -- why"),
        said(Form::Ignore, &[], Some("why"))
    );
    // Two dashes in a name, or without a blank on both sides, are no apart.
    assert_eq!(
        of("lint-ignore a--b c --d e-- --"),
        said(Form::Ignore, &["a--b", "c", "--d", "e--"], None)
    );
    assert_eq!(
        of("lint-ignore a --\tb"),
        said(Form::Ignore, &["a"], Some("b"))
    );
}

#[test]
fn a_directive_starts_any_line_of_a_doc_comment() {
    let text = "*\n * Reads it.\n * @lint-ignore-next-line a (why)\n * lint-disable\n ";
    assert_eq!(of(text), said(Form::IgnoreNextLine, &["a", "(why)"], None));
    assert_eq!(of("** lint-enable"), said(Form::Enable, &[], None));
    assert_eq!(of("@@lint-enable"), None);
}
