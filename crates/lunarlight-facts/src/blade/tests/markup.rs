//! The HTML of a template: its elements, its comments, and what a script
//! or a style sheet holds.

use super::*;
use crate::CommentKind;

/// The arguments of `call`, as their names, their text and whether each is
/// spread.
fn given<'a>(source: &'a str, call: &'a Call) -> Vec<(Option<&'a str>, &'a str, bool)> {
    call.arguments
        .iter()
        .map(|given| {
            let value = given.value.at.text(source).unwrap();
            (given.name.as_deref(), value, given.spread)
        })
        .collect()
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
            (Some("class"), "\"a {{ $b }}\"", false),
            (Some(":title"), "\"x\"", false),
            (Some("@click"), "\"go()\"", false),
            (Some("x-data"), "x-data", false),
            (None, "$attributes", true),
            (None, "$more", true),
            (Some("class"), "['c' => $d]", false),
            (Some("id"), "e", false),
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
            (Some("disabled"), "disabled", false),
            (Some("type"), "\"x\"", false),
            (Some("@foo"), "@foo", false),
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

#[test]
fn the_html_of_verbatim_text_is_read_and_blade_in_it_is_text() {
    let source = "@verbatim<div class=\"a {{ b }}\" @click='go()' hidden v=x>Hi {{ name }}<br/>@if($c)</div><!-- {{ d }} --><script>{{ e }}</script><p\n@endverbatim<b>{{ f() }}</b>";
    let facts = read(source);
    let names: Vec<_> = facts
        .calls
        .iter()
        .map(|call| (call.kind, call.name.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            (CallKind::Element, Some("div")),
            (CallKind::Element, Some("br")),
            (CallKind::Element, Some("script")),
            (CallKind::Element, Some("p")),
            (CallKind::Element, Some("b")),
            (CallKind::Function, Some("f")),
        ]
    );
    let div = facts.calls.first().unwrap();
    assert_eq!(
        div.at.text(source),
        Some("<div class=\"a {{ b }}\" @click='go()' hidden v=x>")
    );
    assert_eq!(
        given(source, div),
        [
            (Some("class"), "\"a {{ b }}\"", false),
            (Some("@click"), "'go()'", false),
            (Some("hidden"), "hidden", false),
            (Some("v"), "x", false),
        ]
    );
    let values: Vec<_> = div
        .arguments
        .iter()
        .filter_map(|given| match &given.value.kind {
            Kind::Text(text) => Some((text.quote, text.value().unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        values,
        [
            (Quote::Double, "a {{ b }}"),
            (Quote::Single, "go()"),
            (Quote::Bare, "x"),
        ]
    );
    // The `<p` that `@endverbatim` cuts short is a tag never closed.
    assert_eq!(shown(source), ["Hi {{ name }}", "@if($c)"]);
    let comments: Vec<_> = facts.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(comments, [CommentKind::Markup]);
    assert_eq!(errors(source), [("syntax", "<p")]);
}

#[test]
fn an_element_whose_name_an_echo_writes_has_no_name() {
    // Blade writes the name when the page is made, so it is not known.
    let source = "<{{ $level }} class=\"a\">Hi</{{ $level }}>";
    let facts = read(source);
    let [element] = facts.calls.as_slice() else {
        panic!("{:?}", facts.calls);
    };
    assert_eq!(
        (element.kind, element.name.as_deref()),
        (CallKind::Element, None)
    );
    assert_eq!(element.at.text(source), Some("<{{ $level }} class=\"a\">"));
    assert_eq!(given(source, element), [(Some("class"), "\"a\"", false)]);
    assert_eq!(shown(source), ["Hi"]);
    assert_eq!(facts.errors, []);
    // So it is where an echo writes a part of the name.
    let source = "<h{{ $n }}{!! $m !!}-x>Hi</h{{ $n }}>";
    let facts = read(source);
    let names: Vec<_> = facts
        .calls
        .iter()
        .map(|call| call.name.as_deref())
        .collect();
    assert_eq!(names, [None]);
    assert_eq!(
        facts.calls.first().unwrap().at.text(source),
        Some("<h{{ $n }}{!! $m !!}-x>")
    );
    assert_eq!(shown(source), ["Hi"]);
}

#[test]
fn the_echo_that_names_a_tag_is_read_as_an_echo_in_the_text_is() {
    let source = "<{{ heading('a') }}>T</{{ heading('b') }}><p{>U</p{>";
    assert_eq!(
        calls(source),
        [
            call(CallKind::Element, "", "<{{ heading('a') }}>"),
            call(CallKind::Function, "heading", "heading('a')"),
            call(CallKind::Function, "heading", "heading('b')"),
            call(CallKind::Element, "p{", "<p{>"),
        ]
    );
    let facts = read(source);
    let literals: Vec<_> = facts
        .strings
        .iter()
        .map(|literal| (literal.at.text(source).unwrap(), literal.position))
        .collect();
    assert_eq!(
        literals,
        [
            ("'a'", Position::Argument { call: 1, index: 0 }),
            ("T", Position::Output),
            ("'b'", Position::Argument { call: 2, index: 0 }),
            ("U", Position::Output),
        ]
    );
    // A `>` in the echo ends neither tag.
    let source = "<{{ $a > 1 ? $b : $c }}>Hi</{{ $a > 1 ? $b : $c }}>";
    assert_eq!(read(source).calls.len(), 1);
    assert_eq!(shown(source), ["Hi"]);
    // A comment is no echo, and an echo that is never closed names nothing.
    assert_eq!(calls("<{{-- a --}}>"), []);
    assert_eq!(calls("<{{-- a"), []);
    assert_eq!(errors("<{{ $a"), [("syntax", "{{"), ("syntax", "<")]);
    let names: Vec<_> = read("<{{ $a")
        .calls
        .iter()
        .map(|call| call.name.clone())
        .collect();
    assert_eq!(names, [None]);
}

#[test]
fn verbatim_text_in_a_comment_and_a_lone_angle_bracket_are_no_element() {
    let hidden = "<!-- @verbatim<b>x</b> @endverbatim -->";
    assert_eq!(read(hidden).calls, []);
    let lone = "@verbatim a < b @endverbatim";
    assert_eq!(read(lone).calls, []);
    assert_eq!(shown(lone), [" a < b "]);
}

#[test]
fn a_verbatim_value_whose_quote_is_never_closed_runs_to_the_end() {
    for (source, written) in [
        ("@verbatim<p a=\"bc@endverbatim", "bc"),
        ("@verbatim<p a='@endverbatim", ""),
    ] {
        let facts = read(source);
        let values: Vec<_> = facts.calls[0]
            .arguments
            .iter()
            .filter_map(|given| match &given.value.kind {
                Kind::Text(text) => Some(text.value().unwrap()),
                _ => None,
            })
            .collect();
        assert_eq!(values, [written], "{source}");
        assert_eq!(errors(source), [("syntax", "<p")], "{source}");
    }
}
