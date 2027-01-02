//! The HTML of a PHP file: its elements, its text and its comments, and the
//! PHP in its tags.

use crate::php::read;
use crate::testing::shape;
use crate::{Argument, CallKind, ErrorKind, Kind, Position, Value};

/// The text of `value`, where it is text.
fn said(value: &Value) -> Option<&str> {
    match &value.kind {
        Kind::Text(text) => text.value(),
        _ => None,
    }
}

/// What the output of `source` writes, in order.
fn shown(source: &str) -> Vec<&str> {
    let facts = read(source);
    let output = facts.strings.iter();
    let output = output.filter(|literal| literal.position == Position::Output);
    output
        .map(|literal| literal.at.text(source).unwrap())
        .collect()
}

/// The names of the arguments of an element.
fn names(arguments: &[Argument]) -> Vec<Option<&str>> {
    arguments
        .iter()
        .map(|argument| argument.name.as_deref())
        .collect()
}

#[test]
fn html_is_read_as_elements_text_and_comments() {
    let source = "<!DOCTYPE html>\n<p class=\"a\" hidden data-x='y' title=b>Hi <b>there</b></p>\n<!-- c <d> -->\n<script>if (a < b) {}</script><style>p{}</style>\n<?php f(); ?>\n";
    let facts = read(source);
    let calls: Vec<_> = facts
        .calls
        .iter()
        .map(|call| (call.kind, call.name.as_deref().unwrap()))
        .collect();
    assert_eq!(
        calls,
        [
            (CallKind::Function, "f"),
            (CallKind::Element, "p"),
            (CallKind::Element, "b"),
            (CallKind::Element, "script"),
            (CallKind::Element, "style"),
        ]
    );
    let p = &facts.calls[1];
    assert_eq!(
        p.at.text(source),
        Some("<p class=\"a\" hidden data-x='y' title=b>")
    );
    assert_eq!(
        names(&p.arguments),
        [Some("class"), Some("hidden"), Some("data-x"), Some("title")]
    );
    let values: Vec<_> = p.arguments.iter().map(|given| said(&given.value)).collect();
    assert_eq!(values, [Some("a"), None, Some("y"), Some("b")]);
    assert_eq!(p.arguments[1].value.kind, Kind::Boolean(true));
    assert_eq!(p.arguments[0].value.at.text(source), Some("\"a\""));
    assert_eq!(shown(source), ["Hi ", "there"]);
    let attribute = facts.strings.first().unwrap();
    assert_eq!(attribute.position, Position::Argument { call: 1, index: 0 });
    let comments: Vec<_> = facts
        .comments
        .iter()
        .map(|comment| comment.text.as_str())
        .collect();
    assert_eq!(comments, [" c <d> "]);
    assert_eq!(facts.errors, []);
}

#[test]
fn php_in_a_tag_gives_what_it_echoes() {
    let source = "<a href=\"<?= $url ?>\" title=\"Go <?= __('to') ?> now\" <?= $more ?> data-n=\"<?php if ($a) { echo 1; } ?>\" data-m=\"<?php echo $b, $c; ?>\">x</a>";
    let facts = read(source);
    let a = facts
        .calls
        .iter()
        .find(|call| call.kind == CallKind::Element)
        .unwrap();
    assert_eq!(
        names(&a.arguments),
        [
            Some("href"),
            Some("title"),
            None,
            Some("data-n"),
            Some("data-m")
        ]
    );
    let href = &a.arguments[0].value;
    assert_eq!(href.at.text(source), Some("$url"));
    let Kind::Joined(title) = &a.arguments[1].value.kind else {
        panic!("{:?}", a.arguments[1].value);
    };
    let parts: Vec<_> = title.iter().map(said).collect();
    assert_eq!(parts, [Some("Go "), None, Some(" now")]);
    assert_eq!(title[1].at.text(source), Some("__('to')"));
    let more = &a.arguments[2];
    assert!(more.spread);
    assert_eq!(more.value.at.text(source), Some("$more"));
    assert_eq!(a.arguments[3].value.at.text(source), Some("1"));
    assert_eq!(a.arguments[4].value.kind, Kind::Other);
    let parted: Vec<_> = facts
        .strings
        .iter()
        .filter(|literal| literal.partial)
        .map(|literal| literal.at.text(source).unwrap())
        .collect();
    assert_eq!(parted, ["Go ", " now"]);
    assert_eq!(shown(source), ["x"]);
}

#[test]
fn what_php_joins_in_an_attribute_is_joined_with_its_text() {
    let source = "<a b=\"c<?= 'd' . $e ?>\" f=\"<?= 'g' . $h ?>\">";
    let facts = read(source);
    let values: Vec<_> = (facts.calls[0].arguments.iter())
        .map(|given| shape(source, &given.value))
        .collect();
    assert_eq!(values, ["+[c, 'd', $e]", "+['g', $h]"]);
}

#[test]
fn an_attribute_php_writes_out_on_a_condition_is_named_by_its_text() {
    let source = "<option <?php if ($on): ?>selected<?php endif; ?> value=\"<?= $v ?>a\">";
    let facts = read(source);
    let option = facts
        .calls
        .iter()
        .find(|call| call.kind == CallKind::Element)
        .unwrap();
    assert_eq!(names(&option.arguments), [Some("selected"), Some("value")]);
    assert_eq!(option.arguments[0].value.kind, Kind::Boolean(true));
    assert_eq!(
        option.arguments[0].value.at.text(source),
        Some("<?php if ($on): ?>selected<?php endif; ?>")
    );
    let Kind::Joined(value) = &option.arguments[1].value.kind else {
        panic!("{:?}", option.arguments[1].value);
    };
    assert_eq!(value[0].at.text(source), Some("$v"));
    assert_eq!(said(&value[1]), Some("a"));
}

#[test]
fn html_in_a_function_is_in_it() {
    let source = "<?php function f() { ?><p>Hi</p><?php }";
    let facts = read(source);
    let p = facts.calls.first().unwrap();
    assert_eq!((p.kind, p.within), (CallKind::Element, Some(0)));
    assert_eq!(facts.strings.first().unwrap().within, Some(0));
}

#[test]
fn what_is_no_tag_is_text() {
    assert_eq!(shown("a < b <3"), ["a < b <3"]);
    assert_eq!(read("a < b <3").calls, []);
    assert_eq!(shown("a </3 b"), ["a </3 b"]);
}

#[test]
fn the_literals_of_the_html_and_the_php_are_in_the_order_of_the_source() {
    let source = "<p>a</p><?php echo 'b'; ?>c<?php f('d');";
    let facts = read(source);
    let literals: Vec<_> = facts
        .strings
        .iter()
        .map(|literal| literal.at.text(source).unwrap())
        .collect();
    assert_eq!(literals, ["a", "'b'", "c", "'d'"]);
}

#[test]
fn a_script_or_a_style_sheet_holds_no_text() {
    assert_eq!(shown("<SCRIPT>x</script>y"), ["y"]);
    assert_eq!(shown("<style>x"), Vec::<&str>::new());
    // HTML reads `/>` as `>` where the element is no empty one.
    assert_eq!(shown("<script/>x"), Vec::<&str>::new());
    assert_eq!(shown("<style>a</styles>b</style>c"), ["c"]);
}

#[test]
fn what_is_never_closed_runs_to_the_end() {
    let facts = read("a <p class=\"b");
    assert_eq!(facts.errors.len(), 1);
    assert_eq!(facts.errors[0].kind, ErrorKind::Syntax);
    let p = &facts.calls[0];
    assert_eq!(said(&p.arguments[0].value), Some("b"));
    let closing = read("a</p");
    assert_eq!(closing.errors.len(), 1);
    assert_eq!(shown("a</p"), ["a"]);
    let comment = read("<!-- a");
    assert_eq!(comment.comments[0].text, " a");
    assert_eq!(comment.errors, []);
    assert_eq!(read("<!-->").comments[0].text, "");
}
