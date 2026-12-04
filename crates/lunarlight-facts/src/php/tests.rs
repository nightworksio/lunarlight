//! What the vectors cannot hold: sources that are generated, and the tree.

use super::*;
use crate::{Element, Kind, Position, Value};

/// How often a construct is repeated to find a reader that calls itself once
/// for each.
const OFTEN: usize = 20_000;

/// The facts of `source`, read on a stack that is enough for the frames of a
/// debug build at the parser's own depth, and not for one frame each time
/// something is repeated [`OFTEN`].
fn deep(source: String) -> Facts {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || read(&source))
        .unwrap()
        .join()
        .unwrap()
}

/// The places of every value in `value` that is not an array, in order.
fn leaves(value: &Value, found: &mut Vec<Location>) {
    let Kind::Array(elements) = &value.kind else {
        found.push(value.at);
        return;
    };
    for Element { key, value, .. } in elements {
        found.extend(key.as_ref().map(|key| key.at));
        leaves(value, found);
    }
}

#[test]
fn an_expression_may_go_on_for_ever() {
    for (repeated, calls, strings) in [
        ("$a = {'x' . }'x';", 0, OFTEN + 1),
        ("$a{->b('x')};", OFTEN, OFTEN),
        ("$a{['x']};", 0, OFTEN),
        ("$a{->b};", 0, 0),
        ("{! }f('x');", 1, 1),
        ("$a = {$b ?: }'x';", 0, 1),
        ("a{::b('x')};", OFTEN, OFTEN),
    ] {
        let (before, rest) = repeated.split_once('{').unwrap();
        let (middle, after) = rest.split_once('}').unwrap();
        let facts = deep(format!("<?php {before}{}{after}", middle.repeat(OFTEN)));
        let found = (facts.calls.len(), facts.strings.len());
        assert_eq!(found, (calls, strings), "{repeated} {:?}", facts.errors);
        assert!(facts.errors.is_empty(), "{repeated} {:?}", facts.errors);
    }
}

#[test]
fn a_source_that_nests_for_ever_is_read_up_to_where_it_is_too_deep() {
    for opening in [
        "(",
        "[",
        "{",
        "f(",
        "array(",
        "fn() => ",
        "function() {",
        "#[A(",
        "match(1) { 1 => ",
        "new class { function f() {",
        "class A { public $a { get { ",
        "if (1) ",
        "if (1): ",
        "$a = ",
        "\"{$a[",
        "`{$a[",
        "<<<A\n{$a[",
        "$",
        "${",
        "namespace {",
        "switch (1) { case 1: ",
        "else if (1) {} ",
        "1 ** ",
        "1 ? ",
        "(int) ",
        "clone ",
        "print ",
        "?><?php {",
        "use A\\{",
    ] {
        let source = format!("<?php f('before'); {}", opening.repeat(OFTEN / 10));
        let facts = deep(source);
        assert_eq!(
            facts.strings.first().unwrap().text.value(),
            Some("before"),
            "{opening}"
        );
        assert!(!facts.errors.is_empty(), "{opening}");
    }
}

#[test]
fn the_deepest_source_is_read_and_one_deeper_is_not() {
    let nested = |depth: usize| {
        let source = format!("<?php {}'x'{};", "[".repeat(depth), "]".repeat(depth));
        deep(source)
    };
    let deepest = nested(tokens::MOST);
    assert_eq!((deepest.strings.len(), deepest.errors.len()), (1, 0));
    let deeper = nested(tokens::MOST + 1);
    let error = deeper.errors.last().unwrap();
    assert_eq!((deeper.strings.len(), error.code), (0, "nesting-too-deep"));
    assert_eq!(error.at.column, "<?php ".len() + tokens::MOST + 1);
}

#[test]
fn brackets_side_by_side_and_brackets_too_many_do_not_nest() {
    for brackets in ["f();", "[1];", "{}", "#[A] fn () => 1;", "f());"] {
        let source = format!("<?php {}g('x');", brackets.repeat(tokens::MOST + 1));
        let facts = deep(source);
        assert_eq!(facts.strings.len(), 1, "{brackets}");
        let deep = facts
            .errors
            .iter()
            .any(|error| error.code == "nesting-too-deep");
        assert!(!deep, "{brackets}");
    }
}

#[test]
fn what_lies_between_the_values_of_an_array_can_be_copied_as_it_stands() {
    let source = "<?php\n// é\nreturn [ # one\n  'a' /* k */ => 'b', // after\n  \"c\" => [ 'd', /* ☕ */ ...$e, ],\n  <<<X\n  f\n  X => ( 'g' . h() ) ,\n]; // end\n";
    let facts = read(source);
    let mut found = Vec::new();
    leaves(
        facts.exits.first().unwrap().value.as_ref().unwrap(),
        &mut found,
    );
    let texts: Vec<_> = found.iter().map(|at| at.text(source).unwrap()).collect();
    let nowhere = [
        "'a'",
        "'b'",
        "\"c\"",
        "'d'",
        "$e",
        "<<<X\n  f\n  X",
        "'g' . h()",
    ];
    assert_eq!(texts, nowhere);

    // Every value replaced by itself, and everything between them copied.
    let mut copied = String::new();
    let mut copied_to = 0;
    for at in found {
        copied.push_str(source.get(copied_to..at.start).unwrap());
        copied.push_str(at.text(source).unwrap());
        copied_to = at.end;
    }
    copied.push_str(source.get(copied_to..).unwrap());
    assert_eq!(copied, source);
}

#[test]
fn the_tree_is_there_for_what_the_facts_leave_out() {
    let source = "<?php /* why */ $a = 1;";
    let (facts, comments) = read_with(source, |parsed| {
        let lines = Lines::new(source);
        let range = |span: Span| span.start as usize..span.end as usize;
        let comments = parsed
            .comments
            .iter()
            .map(|comment| lines.locate(range(comment.span)));
        comments.collect::<Vec<_>>()
    });
    assert_eq!(facts, Facts::default());
    let [comment] = comments.try_into().unwrap();
    assert_eq!(
        (comment.text(source), comment.column),
        (Some("/* why */"), 7)
    );
}

#[test]
fn blank_text_around_the_code_is_no_fact() {
    for source in ["\u{feff}<?php f();", "\n <?php f(); ?>\n\n", " \t\r\n"] {
        assert_eq!(read(source).strings, [], "{source:?}");
    }
    let facts = read("\u{feff}Hi<?php f();");
    let literal = facts.strings.first().unwrap();
    assert_eq!((literal.position, literal.at.start), (Position::Output, 0));
}

#[test]
fn an_error_says_what_is_wrong() {
    let facts = read("<?php f(;");
    let error = facts.errors.first().unwrap();
    assert_eq!((error.code, error.message.is_empty()), ("expected", false));
    assert_eq!(error.at.start, 8);
}
