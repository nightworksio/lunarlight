//! What Blade compiles in the attributes of an element, and what it leaves in
//! those of a component.

use super::*;
use crate::testing::shape;

/// What the first argument of the first call of `source` is, written out, and
/// the calls after that one.
fn first(source: &str) -> (String, Vec<Written>) {
    let facts = read(source);
    let element = facts.calls.first().unwrap();
    assert_eq!(element.kind, CallKind::Element, "{source}");
    let value = &element.arguments.first().unwrap().value;
    (shape(source, value), calls(source).split_off(1))
}

/// The call of the function `name`, written as `at`.
fn function(name: &str, at: &str) -> Written {
    call(CallKind::Function, name, at)
}

#[test]
fn a_directive_in_the_attribute_of_an_element_is_one() {
    let js = || vec![directive("js", "@js(f('a b'))"), function("f", "f('a b')")];
    for (source, value) in [
        ("<p b=\"@js(f('a b'))\" c>", "+[@js(f('a b'))]"),
        ("<p b='@js(f('a b'))' c>", "+[@js(f('a b'))]"),
        ("<p b=@js(f('a b')) c>", "+[@js(f('a b'))]"),
        (
            "<p b = \"x @js(f('a b')).y\" c>",
            "+[x , @js(f('a b')), .y]",
        ),
        (
            "<p b=\"\n  x\n  @js(f('a b'))\n\" c>",
            "+[\n  x\n  , @js(f('a b')), \n]",
        ),
    ] {
        let facts = read(source);
        assert_eq!(first(source), (value.to_owned(), js()), "{source}");
        let element = facts.calls.first().unwrap();
        let names: Vec<_> = (element.arguments.iter())
            .map(|given| given.name.as_deref())
            .collect();
        assert_eq!(names, [Some("b"), Some("c")], "{source}");
        assert_eq!((facts.errors, shown(source)), (vec![], vec![]), "{source}");
    }
}

#[test]
fn the_literals_of_a_value_are_in_the_order_of_the_template() {
    let source = "<p a=\"x @js('y') z {{ 'w' }}\">";
    let facts = read(source);
    let found: Vec<_> = (facts.strings.iter())
        .map(|literal| {
            let text = literal.at.text(source).unwrap();
            (text, literal.position, literal.partial)
        })
        .collect();
    let value = Position::Argument { call: 0, index: 0 };
    let given = Position::Argument { call: 1, index: 0 };
    assert_eq!(
        found,
        [
            ("x ", value, true),
            ("'y'", given, false),
            (" z ", value, true),
            ("'w'", value, true),
        ]
    );
}

#[test]
fn a_directive_ends_by_its_parentheses_and_no_quote_of_the_attribute() {
    let source = r#"<p a="@js(f("a)", 'b"', /* )" */ $c))" d="{{ f("e") }}" g="{!! "h" !!}">i</p>"#;
    let facts = read(source);
    let element = facts.calls.first().unwrap();
    let values: Vec<_> = (element.arguments.iter())
        .map(|given| (given.name.as_deref().unwrap(), shape(source, &given.value)))
        .collect();
    let js = r#"+[@js(f("a)", 'b"', /* )" */ $c))]"#;
    assert_eq!(
        values,
        [
            ("a", js.to_owned()),
            ("d", r#"+[f("e")]"#.to_owned()),
            ("g", r#"+["h"]"#.to_owned()),
        ]
    );
    assert_eq!((facts.errors, shown(source)), (vec![], vec!["i"]));
}

#[test]
fn a_directive_that_writes_no_value_is_a_part_of_one_too() {
    let source = "<p class=\"a @if($b) c @endif @foreach($d as $e) {{ $e }} @endforeach @php($f = g()) @h($i)\">";
    let parts = [
        "a ",
        "@if($b)",
        " c ",
        "@endif",
        " ",
        "@foreach($d as $e)",
        " ",
        "$e",
        " ",
        "@endforeach",
        " ",
        " ",
        "@h($i)",
    ];
    assert_eq!(first(source).0, format!("+[{}]", parts.join(", ")));
    let facts = read(source);
    let bound: Vec<_> = (facts.bindings.iter())
        .map(|binding| binding.name.as_str())
        .collect();
    assert_eq!((bound, facts.errors), (vec!["e", "f"], vec![]));
}

#[test]
fn what_is_no_directive_in_an_attribute_is_text() {
    for value in [
        "me@if(f())",
        "@@js(f())",
        "@@",
        "@",
        "@{{ f() }}",
        "@{!! f() !!}",
        "{ a: 1 }",
        "{{ f(",
        "@media (min-width: 1px)",
        "@media (@if(f()))",
        "@verbatim {{ f() }} @js(f()) @endverbatim",
        "@verbatim",
        "@laravel",
    ] {
        let source = format!("<p a=\"{value}\">");
        let facts = read(&source);
        assert_eq!(facts.calls.len(), 1, "{value}");
        assert_eq!(first(&source).0, format!("\"{value}\""), "{value}");
        let literal = facts.strings.first().unwrap();
        assert_eq!(
            (literal.text.value(), literal.partial, facts.strings.len()),
            (Some(value), false, 1),
            "{value}"
        );
        assert_eq!(facts.errors, [], "{value}");
    }
    // The name of an attribute that starts with an `@` is no directive.
    let source = "<p @click=\"go('a')\" x-on:click.away=\"b\">";
    let names: Vec<_> = read(source).calls[0]
        .arguments
        .iter()
        .map(|given| given.name.clone().unwrap())
        .collect();
    assert_eq!(names, ["@click", "x-on:click.away"]);
    // What follows the text of an unknown directive is read.
    for blank in [" ", ""] {
        let (value, calls) = first(&format!("<p a=\"@media (x y){blank}@js($b)\">"));
        assert_eq!(value, format!("+[@media (x y){blank}, @js($b)]"));
        assert_eq!(calls, [directive("js", "@js($b)")]);
    }
}

#[test]
fn a_directive_in_the_attribute_of_a_component_is_text() {
    let source =
        "<x-a b=\"@js(f('c'))\" ::d='@js(f())' e=\"{!! g() !!} @if(h())\" :i=\"j('@js')\" />";
    let facts = read(source);
    let element = facts.calls.first().unwrap();
    let values: Vec<_> = (element.arguments.iter())
        .map(|given| (given.name.as_deref().unwrap(), shape(source, &given.value)))
        .collect();
    assert_eq!(
        values,
        [
            ("b", "\"@js(f('c'))\"".to_owned()),
            (":d", "'@js(f())'".to_owned()),
            ("e", "+[g(),  @if(h())]".to_owned()),
            ("i", "j('@js')".to_owned()),
        ]
    );
    assert_eq!(
        calls(source).split_off(1),
        [function("g", "g()"), function("j", "j('@js')")]
    );
    // Its values end at their quote, so an echo ends before it or is none.
    let cut = "<x-a b=\"{{ f(\" c=\"}}\" />";
    assert_eq!(first(cut), ("\"{{ f(\"".to_owned(), vec![]));
}

#[test]
fn a_directive_in_a_tag_is_no_attribute_of_it() {
    for tag in ["p", "x-a"] {
        let source =
            format!("<{tag} @checked(f()) @if ($b) c @endif($d) @class ([$e]) @style([$f]) g>");
        let facts = read(&source);
        let element = facts.calls.first().unwrap();
        let values: Vec<_> = (element.arguments.iter())
            .map(|given| (given.name.as_deref().unwrap(), shape(&source, &given.value)))
            .collect();
        let given = [("c", "c"), ("class", "[$e]"), ("style", "[$f]"), ("g", "g")];
        let given = given.map(|(name, value)| (name, value.to_owned()));
        assert_eq!(values, given, "{tag}");
        assert_eq!(
            calls(&source).split_off(1),
            [
                directive("checked", "@checked(f())"),
                function("f", "f()"),
                directive("if", "@if ($b)"),
                directive("endif", "@endif($d)"),
            ],
            "{tag}"
        );
    }
    // Without arguments, one in a component's tag is an attribute.
    assert_eq!(first("<x-a @csrf>"), ("@csrf".to_owned(), vec![]));
}

#[test]
fn an_attribute_whose_directive_is_never_closed_runs_to_the_end() {
    let source = "<p a=\"b @js(f(\" c>d</p>";
    assert_eq!(errors(source).first(), Some(&("syntax", "(")));
    assert_eq!(errors(source).last(), Some(&("syntax", "<p")));
    let element = read(source).calls.into_iter().next().unwrap();
    assert_eq!(element.arguments.len(), 1);
}

#[test]
fn a_close_is_searched_for_again_only_past_the_one_that_was_found() {
    let template = Template::of("a }} b }} c");
    let mut reader = Reader::of(&template);
    assert_eq!(reader.next_close(0, "}}"), Some(2));
    assert_eq!(reader.next_close(2, "}}"), Some(2));
    assert_eq!(reader.closes, [("}}", 0, Some(2))]);
    assert_eq!(reader.next_close(3, "}}"), Some(7));
    assert_eq!(reader.closes, [("}}", 3, Some(7))]);
    // One from before is searched for again.
    assert_eq!(reader.next_close(0, "}}"), Some(2));
    assert_eq!(reader.next_close(8, "}}"), None);
}

#[test]
fn a_block_of_php_in_an_element_s_attribute_is_what_it_echoes() {
    for (block, value) in [
        ("<?= $b ?>", "$b"),
        ("<?=$b;?>", "$b"),
        ("<?= $b // c\n?>", "$b"),
        ("<?php echo $b; ?>", "$b"),
        ("<?PHP\nECHO($b) ?>", "$b"),
        ("<?= 'c' . $b ?>", "'c', $b"),
        (
            "<?= f(\"?>\", '\"', /* ?> */ $b) ?>",
            "f(\"?>\", '\"', /* ?> */ $b)",
        ),
    ] {
        for (open, close) in [("\"", "\""), ("'", "'"), ("", "")] {
            let source = format!("<p a={open}x{block}y{close} z>");
            let facts = read(&source);
            assert_eq!(first(&source).0, format!("+[x, {value}, y]"), "{source}");
            let element = facts.calls.first().unwrap();
            assert_eq!(element.arguments.len(), 2, "{source}");
            assert_eq!((facts.errors, shown(&source)), (vec![], vec![]), "{source}");
        }
    }
}

#[test]
fn a_block_that_echoes_no_one_value_is_a_part_of_no_kind() {
    for block in [
        "<?php f(); ?>",
        "<?php ?>",
        "<?php echo $a, $b; ?>",
        "<?php echo $a; echo $b; ?>",
        "<?php echoes($a); ?>",
        "<?php if ($a): ?>",
        "<?php endif; ?>",
    ] {
        let source = format!("<p a=\"x {block}\" z>");
        assert_eq!(first(&source).0, format!("+[x , {block}]"));
        let facts = read(&source);
        let value = &facts
            .calls
            .first()
            .unwrap()
            .arguments
            .first()
            .unwrap()
            .value;
        let Kind::Joined(parts) = &value.kind else {
            panic!("{value:?}")
        };
        assert_eq!(parts.last().unwrap().kind, Kind::Other, "{block}");
        assert_eq!(facts.errors, [], "{block}");
    }
    let source = "<p a=\"<?php f(g()); ?>\">";
    let called = [function("f", "f(g())"), function("g", "g()")];
    assert_eq!(first(source).1, called);
    for block in ["<?= ?>", "<?=;?>", "<?php echo; ?>"] {
        let source = format!("<p a=\"x {block}\" z>");
        assert_eq!(first(&source).0, format!("+[x , {block}]"));
        assert!(!errors(&source).is_empty(), "{block}");
    }
    // One that is never closed runs to the end.
    let unclosed = errors("<p a=\"<?= $b\">");
    assert_eq!(unclosed.last(), Some(&("syntax", "<p")));
}

#[test]
fn a_block_of_php_in_a_component_s_attribute_is_text_but_for_blade_s_own_echo() {
    let source = "<x-a b=\"c <?php echo f($d); ?>\" e=\"<?= g() ?>\" h='<?php echo $i ?>' />";
    let facts = read(source);
    let element = facts.calls.first().unwrap();
    let values: Vec<_> = (element.arguments.iter())
        .map(|given| shape(source, &given.value))
        .collect();
    assert_eq!(
        values,
        ["+[c , f($d)]", "\"<?= g() ?>\"", "'<?php echo $i ?>'"]
    );
    assert_eq!(calls(source).split_off(1), [function("f", "f($d)")]);
    assert_eq!(facts.errors, []);
    // Blade finds no component in a tag with PHP in a value without quotes.
    let (value, calls) = first("<x-a b=<?= f('a b') ?> c />");
    assert_eq!(value, "+[f('a b')]");
    assert_eq!(calls, [function("f", "f('a b')")]);
}

#[test]
fn php_starts_and_ends_where_its_own_tokens_say() {
    let source =
        "a<?php f('?>', \"?>\", /* ?> */ g()); // h ?>b<? i() ?>c<?phpx d<?PHP\nj();?>\n k";
    let names: Vec<_> = calls(source).into_iter().map(|(_, name, _)| name).collect();
    assert_eq!(names, ["f", "g", "j"]);
    assert_eq!(shown(source), ["a", "b<? i() ?>c<?phpx d", "\n k"]);
    // `<?` alone is text in an attribute too.
    let short = "<p a=\"<? f() ?>\">";
    assert_eq!(first(short), ("\"<? f() ?>\"".to_owned(), vec![]));
}
