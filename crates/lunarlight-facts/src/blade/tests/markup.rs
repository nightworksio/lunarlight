//! The HTML of a template: its elements, its comments, and what a script
//! or a style sheet holds.

use super::*;
use crate::CommentKind;

/// The arguments of `call`, as their names, their text and whether each is
/// spread.
fn given<'source>(source: &'source str, call: &Call) -> Vec<(Option<String>, &'source str, bool)> {
    call.arguments
        .iter()
        .map(|given| {
            let value = given.value.at.text(source).unwrap();
            (given.name.clone(), value, given.spread)
        })
        .collect()
}

/// `name`, as an argument's.
fn named(name: &str) -> Option<String> {
    Some(name.to_owned())
}

#[test]
fn an_element_is_read_with_its_attributes_as_text() {
    let source = "<div class=\"a {{ $b }}\" :title=\"x\" @click=\"go()\" x-data\n {{ $attributes }} {!! $more !!} @class(['c' => $d]) id=e>Hi</div>";
    let facts = read(source);
    let div = facts.calls.first().unwrap();
    assert_eq!(
        (div.kind, div.name.as_deref()),
        (CallKind::Element, Some("div"))
    );
    assert_eq!(
        div.at.text(source).map(|tag| tag.ends_with("id=e>")),
        Some(true)
    );
    assert_eq!(
        given(source, div),
        [
            (named("class"), "\"a {{ $b }}\"", false),
            (named(":title"), "\"x\"", false),
            (named("@click"), "\"go()\"", false),
            (named("x-data"), "x-data", false),
            (None, "$attributes", true),
            (None, "$more", true),
            (named("class"), "['c' => $d]", false),
            (named("id"), "e", false),
        ]
    );
    assert_eq!(shown(source), ["Hi"]);
    assert_eq!(facts.errors, []);
}

#[test]
fn a_directive_and_php_in_a_tag_are_no_attributes() {
    let source = "<input @checked($on) @if($a) disabled @endif <?php echo f(); ?> type=\"x\" @foo>";
    let names: Vec<_> = calls(source)
        .into_iter()
        .map(|(kind, name, _)| (kind, name))
        .collect();
    assert_eq!(
        names,
        [
            (CallKind::Element, "input".to_owned()),
            (CallKind::Directive, "checked".to_owned()),
            (CallKind::Directive, "if".to_owned()),
            (CallKind::Directive, "endif".to_owned()),
            (CallKind::Function, "f".to_owned()),
        ]
    );
    let facts = read(source);
    assert_eq!(
        given(source, facts.calls.first().unwrap()),
        [
            (named("disabled"), "disabled", false),
            (named("type"), "\"x\"", false),
            (named("@foo"), "@foo", false),
        ]
    );
    assert_eq!((facts.errors, shown(source)), (vec![], Vec::<&str>::new()));
}

#[test]
fn a_closing_tag_and_a_declaration_are_nothing() {
    let source = "<!DOCTYPE html>\n<p>a</p >b</P>";
    assert_eq!(calls(source), [call(CallKind::Element, "p", "<p>")]);
    assert_eq!(shown(source), ["a", "b"]);
    assert_eq!(errors("a</p"), [("syntax", "</")]);
    assert_eq!(shown("a<!x"), ["a"]);
    assert_eq!(shown("a < b <3 <"), ["a < b <3 <"]);
    assert_eq!(shown("a </3 b"), ["a </3 b"]);
}

#[test]
fn a_comment_of_html_is_one_whose_blade_is_read() {
    let source = "a<!-- <p>{{ f() }} b -->c<!-->d<!-- e";
    let facts = read(source);
    let comments: Vec<_> = (facts.comments.iter())
        .map(|comment| (comment.kind, comment.text.as_str()))
        .collect();
    assert_eq!(
        comments,
        [
            (CommentKind::Markup, " <p>{{ f() }} b "),
            (CommentKind::Markup, ""),
            (CommentKind::Markup, " e"),
        ]
    );
    assert_eq!(calls(source), [call(CallKind::Function, "f", "f()")]);
    assert_eq!(shown(source), ["a", "c", "d"]);
    assert_eq!(facts.errors, []);
}

#[test]
fn what_a_script_or_a_style_sheet_holds_is_no_text() {
    let source = "<script>if (a < b) { x('{{ $y }}') }</script>z<STYLE>p { }</style >";
    let names: Vec<_> = calls(source).into_iter().map(|(_, name, _)| name).collect();
    assert_eq!(names, ["script", "STYLE"]);
    assert_eq!(read(source).strings.len(), 1);
    assert_eq!(shown(source), ["z"]);
    // One that is never closed holds the rest of the template.
    assert_eq!(shown("<script>a</p>b"), Vec::<&str>::new());
    // HTML reads `/>` as `>` where the element is no empty one.
    assert_eq!(shown("<script/>a</script>b"), ["b"]);
    assert_eq!(shown("<style>a</styles>b</style>c"), ["c"]);
}

#[test]
fn a_tag_that_is_never_closed_runs_to_the_end() {
    assert_eq!(errors("a <p class=\"b"), [("syntax", "<p")]);
    assert_eq!(errors("<p {{ $a"), [("syntax", "{{"), ("syntax", "<p")]);
}
