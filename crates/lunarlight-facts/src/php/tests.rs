//! What the vectors cannot hold: sources that are generated, and the tree.

use super::depth::MOST_BRACKETS;
use super::*;
use crate::testing::{deep, shape};
use crate::{Element, Kind, MOST_DEPTH, Position, Quote, Step, Value};

/// How often a construct is repeated to find a reader that calls itself once
/// for each.
const OFTEN: usize = 20_000;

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
        let facts = deep(
            read,
            format!("<?php {before}{}{after}", middle.repeat(OFTEN)),
        );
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
        let facts = deep(read, source);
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
        deep(read, source)
    };
    let deepest = nested(MOST_BRACKETS);
    assert_eq!((deepest.strings.len(), deepest.errors.len()), (1, 0));
    let deeper = nested(MOST_BRACKETS + 1);
    let error = deeper.errors.last().unwrap();
    assert_eq!(
        (deeper.strings.len(), error.kind),
        (0, ErrorKind::NestingTooDeep)
    );
    assert_eq!(error.at.position.column, "<?php ".len() + MOST_BRACKETS + 1);
}

#[test]
fn brackets_side_by_side_and_brackets_too_many_do_not_nest() {
    for brackets in ["f();", "[1];", "{}", "#[A] fn () => 1;", "f());"] {
        let source = format!("<?php {}g('x');", brackets.repeat(MOST_BRACKETS + 1));
        let facts = deep(read, source);
        assert_eq!(facts.strings.len(), 1, "{brackets}");
        let deep = facts
            .errors
            .iter()
            .any(|error| error.kind == ErrorKind::NestingTooDeep);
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
    let source = "<?php /* why */ $a + 1;";
    let (facts, comments) = read_with(source, |parsed| {
        let lines = Lines::new(source);
        let range = |span: Span| span.start as usize..span.end as usize;
        let comments = parsed
            .comments
            .iter()
            .map(|comment| lines.locate(range(comment.span)));
        comments.collect::<Vec<_>>()
    });
    // The sum is no fact, and the parser's own comments are there too.
    assert_eq!((facts.calls, facts.strings), (vec![], vec![]));
    assert_eq!(facts.comments.len(), 1);
    let [comment] = comments.try_into().unwrap();
    assert_eq!(
        (comment.text(source), comment.position.column),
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
    assert_eq!(
        (
            error.kind,
            error.parser_code(),
            error.to_string().is_empty()
        ),
        (ErrorKind::Syntax, Some("expected"), false)
    );
    assert_eq!(error.at.start, 8);
}

#[test]
fn an_error_in_a_string_that_nothing_closes_is_between_two_characters() {
    for source in ["<?php \"\\u{0é", "<?php \"é\\u{0", "<?php \"é\\u{0é $a"] {
        let facts = read(source);
        assert!(facts.errors.len() > 1, "{source} {:?}", facts.errors);
        for error in &facts.errors {
            assert!(error.at.text(source).is_some(), "{source} {error:?}");
        }
    }
}

/// The arguments of the first call of `source`.
fn given(source: &str) -> Vec<Value> {
    let facts = read(source);
    let call = facts.calls.into_iter().next().unwrap();
    call.arguments
        .into_iter()
        .map(|given| given.value)
        .collect()
}

/// How many joined values and choices are inside one another in `value`.
fn depth(value: &Value) -> usize {
    match &value.kind {
        Kind::Joined(values) | Kind::Choice(values) => values
            .iter()
            .map(depth)
            .max()
            .unwrap_or_default()
            .saturating_add(1),
        _ => 0,
    }
}

#[test]
fn what_is_joined_is_given_in_its_order() {
    let source = "<?php f('a.' . $b . ('c' . d()) . \"e{$f}\", 'g', $h + 'i');";
    let values = given(source);
    let shapes: Vec<_> = values.iter().map(|value| shape(source, value)).collect();
    assert_eq!(
        shapes,
        ["+['a.', $b, 'c', d(), \"e{$f}\"]", "'g'", "$h + 'i'"]
    );
    assert_eq!(values.get(2).map(|value| &value.kind), Some(&Kind::Other));
    let Kind::Joined(parts) = &values.first().unwrap().kind else {
        panic!()
    };
    let kinds: Vec<_> = parts
        .iter()
        .map(|part| std::mem::discriminant(&part.kind))
        .collect();
    let text = std::mem::discriminant(&Kind::Text(Text {
        quote: Quote::Single,
        pieces: vec![],
    }));
    assert_eq!(kinds.first(), Some(&text));
    assert_eq!(parts.get(1).map(|part| &part.kind), Some(&Kind::Name));
    assert_eq!(parts.get(3).map(|part| &part.kind), Some(&Kind::Call));
}

#[test]
fn a_signed_number_is_a_number_and_nothing_else_signed_is() {
    let kinds: Vec<Kind> = given("<?php f(-1, +2.5, -$a, !1);")
        .into_iter()
        .map(|value| value.kind)
        .collect();
    assert_eq!(
        kinds,
        [Kind::Number, Kind::Number, Kind::Other, Kind::Other]
    );
}

#[test]
fn what_may_be_there_is_a_choice() {
    let source = "<?php f($a ? 'x' : ($b ?: 'y'), $c ?? 'z', match ($d) { 1, 2 => 'p', default => 'q' . $r }, $s ? 't' . $u : 'v');";
    let shapes: Vec<_> = given(source)
        .iter()
        .map(|value| shape(source, value))
        .collect();
    assert_eq!(
        shapes,
        [
            "?['x', $b, 'y']",
            "?[$c, 'z']",
            "?['p', +['q', $r]]",
            "?[+['t', $u], 'v']",
        ]
    );
}

#[test]
fn a_long_row_of_joined_values_takes_no_stack() {
    let facts = deep(read, format!("<?php f({}'x');", "'x' . ".repeat(OFTEN)));
    let value = &facts
        .calls
        .first()
        .unwrap()
        .arguments
        .first()
        .unwrap()
        .value;
    let Kind::Joined(parts) = &value.kind else {
        panic!()
    };
    assert_eq!(parts.len(), OFTEN + 1);
    let facts = deep(read, format!("<?php f({}'x');", "$a ?: ".repeat(OFTEN)));
    let value = &facts
        .calls
        .first()
        .unwrap()
        .arguments
        .first()
        .unwrap()
        .value;
    let Kind::Choice(parts) = &value.kind else {
        panic!()
    };
    assert_eq!(parts.len(), OFTEN + 1);
}

#[test]
fn values_are_taken_apart_as_deep_as_the_deepest_and_no_deeper() {
    let mut nested = "'z'".to_owned();
    for _ in 0..MOST_DEPTH {
        nested = format!("'a' . ($x ? {nested} : 'b')");
    }
    let value = given(&format!("<?php f({nested});"))
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(depth(&value), MOST_DEPTH);
}

/// Each binding of `source`: its name, its path, the text of its value, and
/// the text of the name.
fn bound(source: &str) -> Vec<(String, Vec<Step>, Option<&str>, &str)> {
    let facts = read(source);
    let text = |at: Location| at.text(source).unwrap();
    let binding = |binding: &crate::Binding| {
        let value = binding.value.as_ref().map(|value| text(value.at));
        (
            binding.name.clone(),
            binding.path.clone(),
            value,
            text(binding.at),
        )
    };
    facts.bindings.iter().map(binding).collect()
}

#[test]
fn an_assignment_binds_a_variable_to_its_value() {
    let found = bound("<?php $t = $this->translator; $n = $m = 1; $a .= 'x'; $this->b = 2;");
    assert_eq!(
        found,
        [
            ("t".to_owned(), vec![], Some("$this->translator"), "$t"),
            ("n".to_owned(), vec![], Some("$m = 1"), "$n"),
            ("m".to_owned(), vec![], Some("1"), "$m"),
        ]
    );
}

#[test]
fn a_list_binds_each_variable_to_its_part_of_the_value() {
    let source = "<?php [$a, [, $c]] = [f(), [1, 2]]; ['k' => $b] = ['k' => g()]; list($x, list(1 => $y, $n => $z)) = $pair;";
    let property = |name: &str| Step::Property(name.to_owned());
    assert_eq!(
        bound(source),
        [
            ("a".to_owned(), vec![], Some("f()"), "$a"),
            ("c".to_owned(), vec![], Some("2"), "$c"),
            ("b".to_owned(), vec![], Some("g()"), "$b"),
            ("x".to_owned(), vec![Step::Index(0)], Some("$pair"), "$x"),
            (
                "y".to_owned(),
                vec![Step::Index(1), Step::Index(1)],
                Some("$pair"),
                "$y"
            ),
            (
                "z".to_owned(),
                vec![Step::Index(1), Step::Computed],
                Some("$pair"),
                "$z"
            ),
        ]
    );
    let keyed = bound("<?php ['a' => $a, -1 => $b] = $c;");
    assert_eq!(keyed[0].1, [property("a")]);
    assert_eq!(keyed[1].1, [Step::Computed]);
}

#[test]
fn the_variables_of_a_loop_are_bound_to_nothing() {
    let source = "<?php foreach ($rows as $key => ['id' => $id]) {} foreach ($rows as $row) {}";
    let property = Step::Property("id".to_owned());
    assert_eq!(
        bound(source),
        [
            ("key".to_owned(), vec![], None, "$key"),
            ("id".to_owned(), vec![property], None, "$id"),
            ("row".to_owned(), vec![], None, "$row"),
        ]
    );
}

#[test]
fn a_modifier_something_else_follows_is_no_part_of_the_class_after_it() {
    // `final;` is wrong, and the class read past it starts at its own
    // `class`.
    let facts = read("<?php\nfinal;\nclass G {}");
    let at: Vec<(usize, usize)> = facts
        .declarations
        .iter()
        .map(|declaration| (declaration.at.start, declaration.at.end))
        .collect();
    assert_eq!(at, [(13, 23)]);
}
