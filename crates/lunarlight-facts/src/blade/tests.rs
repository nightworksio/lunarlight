//! What a template gives, construct by construct.

mod attributes;
mod comments;
mod halves;
mod markup;

use super::*;
use crate::{Kind, Literal, Value};

/// The text at each location `at` answers, of `facts`.
fn written<'source, Fact>(
    source: &'source str,
    facts: &[Fact],
    at: impl Fn(&Fact) -> crate::Location,
) -> Vec<&'source str> {
    facts
        .iter()
        .map(|fact| at(fact).text(source).unwrap())
        .collect()
}

/// A call as [`calls`] writes it.
type Written = (CallKind, String, String);

/// The calls of `source`, as their kind, their name and their text.
fn calls(source: &str) -> Vec<Written> {
    let facts = read(source);
    let call = |call: &Call| {
        let name = call.name.clone().unwrap_or_default();
        (call.kind, name, call.at.text(source).unwrap().to_owned())
    };
    facts.calls.iter().map(call).collect()
}

/// A call of `kind` named `name`, written as `at`.
fn call(kind: CallKind, name: &str, at: &str) -> Written {
    (kind, name.to_owned(), at.to_owned())
}

/// The literals of `source` that are output, as they are written.
fn shown(source: &str) -> Vec<&str> {
    let facts = read(source);
    let output = facts
        .strings
        .iter()
        .filter(|literal| literal.position == Position::Output);
    output
        .map(|literal| literal.at.text(source).unwrap())
        .collect()
}

/// The codes of the errors of `source`, with the text at each.
fn errors(source: &str) -> Vec<(&'static str, &str)> {
    let facts = read(source);
    let error = |error: &Error| (error.code, error.at.text(source).unwrap());
    facts.errors.iter().map(error).collect()
}

/// A directive named `name`, written as `at`.
fn directive(name: &str, at: &str) -> Written {
    call(CallKind::Directive, name, at)
}

#[test]
fn the_text_between_the_code_is_output_unless_it_is_blank() {
    let source = "\u{feff}Pay{{ $a }} \n\t{{ $b }}<b>é</b>";
    assert_eq!(shown(source), ["\u{feff}Pay", "é"]);
    let facts = read(source);
    let last = facts.strings.last().unwrap();
    assert_eq!(last.text.value(), Some("é"));
    assert_eq!(
        (last.text.quote, last.within, last.partial),
        (Quote::Bare, None, false)
    );
    assert_eq!(read(" \n").strings, []);
    assert_eq!(read(""), Facts::default());
}

#[test]
fn an_echo_is_php_whose_text_is_output() {
    let source = "<p>\n  {{ 'Pay' }} {!! __('cart.pay') !!}\n</p>";
    let facts = read(source);
    let found: Vec<_> = facts
        .strings
        .iter()
        .map(|literal| literal.position)
        .collect();
    let pay = Position::Argument { call: 1, index: 0 };
    assert_eq!(found, [Position::Output, pay]);
    assert_eq!(
        written(source, &facts.strings, |literal| literal.at),
        ["'Pay'", "'cart.pay'"]
    );
    let call = facts.calls.get(1).unwrap();
    assert_eq!((call.at.position.line, call.at.position.column), (2, 19));
    assert_eq!(
        call.arguments.first().unwrap().value.at.text(source),
        Some("'cart.pay'")
    );
}

#[test]
fn what_is_unread_of_an_echo_is_an_error_where_the_template_has_it() {
    assert_eq!(errors("a\n{{ f( }} b"), [("expected", "")]);
    let facts = read("a\n{{ f( }}");
    assert_eq!(facts.errors.first().unwrap().at.position.line, 2);
}

#[test]
fn an_echo_that_is_never_closed_runs_to_the_end() {
    assert_eq!(
        errors("a {{ f('x') b"),
        [("syntax", "{{"), ("expected-after", "b")]
    );
    assert_eq!(
        calls("a {!! f('x')"),
        [call(CallKind::Function, "f", "f('x')")]
    );
    assert_eq!(errors("{!! 1"), [("syntax", "{!!")]);
}

#[test]
fn a_comment_gives_nothing() {
    let source = "a{{-- {{ f() }} @if($a) --}}b";
    assert_eq!(read(source).calls, []);
    assert_eq!(shown(source), ["a", "b"]);
    let unclosed = "a{{-- {{ f() }} b";
    assert_eq!(errors(unclosed), [("syntax", "{{--")]);
    assert_eq!((shown(unclosed), read(unclosed).calls), (vec!["a"], vec![]));
}

#[test]
fn what_blade_writes_out_as_it_is_is_text() {
    for source in [
        "a @{{ f() }} b",
        "a @{!! f() !!} b",
        "a @@if(f()) b",
        "@@if b",
        "a@if(f()) b",
        "a_@if b",
        "a1@if b",
        "a @ if b",
        "a @{{ b",
    ] {
        assert_eq!(read(source).calls, [], "{source}");
        assert_eq!(shown(source), [source], "{source}");
    }
    // The second `@` escapes the echo after it, and the first is text.
    assert_eq!(shown("@@{{ f() }}"), ["@@{{ f() }}"]);
    assert_eq!(read("@@{{ f() }}").calls, []);
    // An echo that is never closed after an escaped one is still read.
    assert_eq!(calls("@{{ a {{ f()").len(), 1);
    assert_eq!(calls("@{!! a {!! f()").len(), 1);
}

#[test]
fn what_is_escaped_ends_where_its_close_does() {
    let source = "a @{{ {{}} b {{ f() }}";
    assert_eq!(shown(source), ["a @{{ {{}} b "]);
    assert_eq!(calls(source), [call(CallKind::Function, "f", "f()")]);
}

#[test]
fn an_escape_that_is_never_closed_is_searched_for_once() {
    let template = Template::of("@{{ a @{!! b @{{ c");
    let mut escapes = Reader::of(&template);
    assert_eq!(escapes.escaped(0, "@{{", "}}"), 3);
    assert_eq!(escapes.escaped(6, "@{!!", "!!}"), 10);
    assert_eq!(escapes.closes, [("}}", 3, None), ("!!}", 10, None)]);
    // Nothing closes the first, so nothing closes this one either.
    assert_eq!(escapes.escaped(13, "@{{", "}}"), 16);
    assert_eq!(escapes.closes.len(), 2);
}

#[test]
fn a_directive_is_a_call_with_its_arguments() {
    let source = "a @lang('cart.pay', ['n' => 1]) b";
    let facts = read(source);
    let call = facts.calls.first().unwrap();
    assert_eq!(
        (call.kind, call.name.as_deref()),
        (CallKind::Directive, Some("lang"))
    );
    assert_eq!(call.at.text(source), Some("@lang('cart.pay', ['n' => 1])"));
    assert_eq!(
        written(source, &call.arguments, |given| given.value.at),
        ["'cart.pay'", "['n' => 1]"]
    );
    let literal = facts.strings.get(1).unwrap();
    assert_eq!(literal.position, Position::Argument { call: 0, index: 0 });
    assert_eq!(shown(source), ["a ", " b"]);
}

#[test]
fn a_directive_without_arguments_is_one_where_blade_has_it() {
    assert_eq!(
        calls("@csrf @else @ENDIF @unknown"),
        [
            directive("csrf", "@csrf"),
            directive("else", "@else"),
            directive("ENDIF", "@ENDIF"),
        ]
    );
    assert_eq!(shown("@csrf @unknown"), [" @unknown"]);
    // Its arguments are on the same line as its name.
    assert_eq!(calls("@if  \t($a)"), [directive("if", "@if  \t($a)")]);
    assert_eq!(calls("@if\n($a)"), [directive("if", "@if")]);
    assert_eq!(shown("@if\n($a)"), ["\n($a)"]);
}

#[test]
fn a_directive_blade_does_not_know_is_one_where_its_arguments_are_php() {
    assert_eq!(
        calls("@datetime($at, 'Y')"),
        [directive("datetime", "@datetime($at, 'Y')")]
    );
    assert_eq!(
        calls("@Livewire::styles()"),
        [directive("Livewire::styles", "@Livewire::styles()")]
    );
    let style = "<style>@media (max-width: 600px) { a { b: c } }</style>";
    assert_eq!(calls(style), [call(CallKind::Element, "style", "<style>")]);
    assert_eq!(
        (read(style).errors, shown(style)),
        (vec![], Vec::<&str>::new())
    );
    // What follows a name that is no directive is still read.
    assert_eq!(calls("@media (a {{ f() }})").len(), 1);
    // A known one says what is wrong with its arguments.
    assert_eq!(errors("@if(f(1 2))").first(), Some(&("expected", "2")));
    assert_eq!(calls("@if(f(1 2))").first().unwrap().0, CallKind::Directive);
}

#[test]
fn a_name_goes_on_after_two_colons_only_where_a_word_does() {
    assert_eq!(calls("@a::b(1)"), [directive("a::b", "@a::b(1)")]);
    assert_eq!(calls("@a::(1)"), []);
    assert_eq!(shown("@a::(1)"), ["@a::(1)"]);
    assert_eq!(calls("@if::(1)"), [directive("if", "@if")]);
}

#[test]
fn a_bracket_in_a_string_closes_nothing() {
    let source = r#"@lang('a)\'(', "b)\"(", [f(')')]) c"#;
    let facts = read(source);
    let call = facts.calls.first().unwrap();
    assert_eq!(call.arguments.len(), 3);
    assert_eq!(shown(source), [" c"]);
    assert_eq!(facts.errors, []);
}

#[test]
fn arguments_that_are_never_closed_run_to_the_end_of_a_known_directive() {
    let source = "a @lang('x', f('y') b";
    assert_eq!(errors(source).first(), Some(&("syntax", "(")));
    let found = calls(source);
    assert_eq!(
        found.first(),
        Some(&directive("lang", "@lang('x', f('y') b"))
    );
    assert_eq!(found.len(), 2);
    // One Blade does not know is text.
    assert_eq!(read("a @other('x', b").calls, []);
    assert_eq!(read("a @other('x', b").errors, []);
}

#[test]
fn a_part_whose_first_call_is_no_marker_gives_no_arguments() {
    let source = "f('a')";
    let template = Template::of(source);
    let mut reader = Reader::of(&template);
    reader.facts = read("@csrf");
    let target = Target {
        call: 0,
        index: None,
        partial: true,
    };
    let part = crate::php::read("<?php f('a');");
    assert_eq!(reader.merge(part.clone(), Some(target)), None);
    let literal = reader.facts.strings.first().unwrap();
    assert_eq!(literal.position, Position::Argument { call: 1, index: 0 });
    assert!(!literal.partial);
    // Without a target, a marker is a call like any other.
    let marker = crate::php::read("<?php __blade('a');");
    assert_eq!(reader.merge(marker, None), None);
    assert_eq!(reader.facts.calls.len(), 3);
    let literal = reader.facts.strings.last().unwrap();
    assert_eq!(literal.position, Position::Argument { call: 2, index: 0 });
}

#[test]
fn a_loop_gives_the_list_it_goes_through() {
    for (source, list) in [
        (
            "@foreach($cart->lines() as $key => $line)",
            "$cart->lines()",
        ),
        ("@forelse ( f('as') AS [$a, $b] )", "f('as')"),
        ("@foreach(f(fn($as) => [$as]) as $c)", "f(fn($as) => [$as])"),
        ("@foreach($as->as + A::AS as $c)", "$as->as + A::AS"),
        ("@foreach($class as $c)", "$class"),
        ("@foreach($alias)", "$alias"),
        ("@foreach(asort($a) as $b)", "asort($a)"),
    ] {
        let facts = read(source);
        let call = facts.calls.first().unwrap();
        assert_eq!(call.at.text(source), Some(source), "{source}");
        let given = written(source, &call.arguments, |given| given.value.at);
        assert_eq!(given, [list], "{source}");
    }
    let facts = read("@foreach(__('a') as $b)");
    let literal = facts.strings.first().unwrap();
    assert_eq!(literal.position, Position::Argument { call: 1, index: 0 });
    // A mistake in the names it gives a value is no error, and binds none.
    let facts = read("@foreach($a as $b $c)");
    assert_eq!((facts.errors, facts.bindings), (vec![], vec![]));
    let facts = read("@forelse($a as ['id' => $id])");
    assert_eq!(
        written("@forelse($a as ['id' => $id])", &facts.bindings, |bound| {
            bound.at
        }),
        ["$id"]
    );
    assert_eq!(
        facts.bindings[0].path,
        [crate::Step::Property("id".to_owned())]
    );
}

#[test]
fn a_for_loop_has_no_arguments_and_its_parts_are_read() {
    let source = "@for($i = 0; $i < count($a); $i++) x @endfor";
    let facts = read(source);
    assert_eq!(
        calls(source),
        [
            directive("for", "@for($i = 0; $i < count($a); $i++)"),
            call(CallKind::Function, "count", "count($a)"),
            directive("endfor", "@endfor"),
        ]
    );
    assert_eq!(facts.calls.first().unwrap().arguments, []);
    assert_eq!((facts.errors, shown(source)), (vec![], vec![" x "]));
}

#[test]
fn php_in_a_template_is_read_as_php() {
    let source = "a @php $b = t('c'); @endphp d @php($e = 'f') g <?php echo 'h'; ?> i <?= 'j' ?>";
    let facts = read(source);
    assert_eq!(calls(source), [call(CallKind::Function, "t", "t('c')")]);
    let found: Vec<_> = facts
        .strings
        .iter()
        .map(|literal| literal.position)
        .collect();
    let c = Position::Argument { call: 0, index: 0 };
    let (output, assigned) = (Position::Output, Position::Assigned);
    assert_eq!(
        found,
        [output, c, output, assigned, output, output, output, output]
    );
    assert_eq!(shown(source), ["a ", " d ", " g ", "'h'", " i ", "'j'"]);
    assert_eq!(facts.errors, []);
}

#[test]
fn php_that_is_never_closed_runs_to_the_end() {
    assert_eq!(errors("a @php f('b'); c"), [("syntax", "@php")]);
    assert_eq!(calls("a @php f('b'); c").len(), 1);
    assert_eq!(shown("a @php f('b');"), ["a "]);
    assert_eq!(calls("a <?php f('b');").len(), 1);
    assert_eq!(read("a <?php f('b');").errors, []);
    assert_eq!(
        errors("@php(f()"),
        [("syntax", "("), ("unclosed-delimiter", "")]
    );
}

#[test]
fn verbatim_text_is_text() {
    let source = "a @verbatim {{ f() }} @if($b) @endverbatim c";
    assert_eq!(read(source).calls, []);
    assert_eq!(shown(source), ["a ", " {{ f() }} @if($b) ", " c"]);
    let unclosed = "a @verbatim {{ f() }}";
    assert_eq!(errors(unclosed), [("syntax", "@verbatim")]);
    assert_eq!(shown(unclosed), ["a ", " {{ f() }}"]);
    assert_eq!(read("@verbatim @endverbatim").strings, []);
}

#[test]
fn a_component_is_an_element_with_its_attributes() {
    let source = "<x-alert type=\"error\" :message=\"__('m')\" :$user ::show='a' wide\n {{ $attributes }} @class(['p' => $q]) @style(['r']) to=b on>x</x-alert>";
    let facts = read(source);
    let element = facts.calls.first().unwrap();
    assert_eq!(
        (element.kind, element.name.as_deref()),
        (CallKind::Element, Some("x-alert"))
    );
    assert_eq!(
        element.at.text(source).map(|tag| tag.ends_with(" on>")),
        Some(true)
    );
    let given: Vec<_> = (element.arguments.iter())
        .map(|given| {
            let value = given.value.at.text(source).unwrap();
            (given.name.as_deref(), value, given.spread)
        })
        .collect();
    assert_eq!(
        given,
        [
            (Some("type"), "\"error\"", false),
            (Some("message"), "__('m')", false),
            (Some("user"), "$user", false),
            (Some(":show"), "'a'", false),
            (Some("wide"), "wide", false),
            (None, "$attributes", true),
            (Some("class"), "['p' => $q]", false),
            (Some("style"), "['r']", false),
            (Some("to"), "b", false),
            (Some("on"), "on", false),
        ]
    );
    let kinds: Vec<_> = element
        .arguments
        .iter()
        .map(|given| &given.value.kind)
        .collect();
    let quotes: Vec<_> = kinds
        .iter()
        .filter_map(|kind| match kind {
            Kind::Text(text) => Some((text.quote, text.value().unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        quotes,
        [
            (Quote::Double, "error"),
            (Quote::Single, "a"),
            (Quote::Bare, "b")
        ]
    );
    assert_eq!(kinds.get(4), Some(&&Kind::Boolean(true)));
    assert_eq!(kinds.get(9), Some(&&Kind::Boolean(true)));
    assert_eq!(shown(source), ["x"]);
    let error = Literal {
        text: Text {
            quote: Quote::Double,
            pieces: vec![Piece::Text("error".to_owned())],
        },
        position: Position::Argument { call: 0, index: 0 },
        partial: false,
        at: element.arguments.first().unwrap().value.at,
        within: None,
    };
    assert_eq!(facts.strings.first(), Some(&error));
    let message = facts.strings.get(1).unwrap();
    assert_eq!(message.position, Position::Argument { call: 1, index: 0 });
    let p = facts.strings.get(3).unwrap();
    assert_eq!(
        (p.position, p.at.text(source)),
        (Position::Key, Some("'p'"))
    );
    let r = facts.strings.get(4).unwrap();
    assert_eq!(r.position, Position::Element);
}

#[test]
fn a_bound_attribute_without_a_value_says_it_is_so() {
    let source = "<x-a :b />";
    let element = read(source).calls.into_iter().next().unwrap();
    let given = element.arguments.first().unwrap();
    assert_eq!(
        (given.name.as_deref(), &given.value.kind),
        (Some("b"), &Kind::Boolean(true))
    );
    assert_eq!(element.at.text(source), Some(source));
}

/// The text of each value that `value` joins.
fn joined<'source>(source: &'source str, value: &Value) -> Vec<&'source str> {
    let Kind::Joined(values) = &value.kind else {
        panic!("{value:?}")
    };
    written(source, values, |value| value.at)
}

#[test]
fn text_with_echoes_in_an_attribute_is_joined() {
    let source = "<x-a title=\"Hi {{ $name }}, {{ 'you' . $c }}{{ f() }}!\" b='{{ $c }}'>";
    let facts = read(source);
    let element = facts.calls.first().unwrap();
    let title = &element.arguments.first().unwrap().value;
    assert_eq!(
        title.at.text(source),
        Some("\"Hi {{ $name }}, {{ 'you' . $c }}{{ f() }}!\"")
    );
    assert_eq!(
        joined(source, title),
        ["Hi ", "$name", ", ", "'you'", "$c", "f()", "!"]
    );
    let parts: Vec<_> = facts
        .strings
        .iter()
        .map(|literal| {
            (
                literal.at.text(source).unwrap(),
                literal.position,
                literal.partial,
            )
        })
        .collect();
    let title = Position::Argument { call: 0, index: 0 };
    assert_eq!(
        parts,
        [
            ("Hi ", title, true),
            (", ", title, true),
            ("'you'", title, true),
            ("!", title, true)
        ]
    );
    assert_eq!(
        calls(source).get(1),
        Some(&call(CallKind::Function, "f", "f()"))
    );
    let b = &element.arguments.get(1).unwrap().value;
    assert_eq!(joined(source, b), ["$c"]);
    // An echo that is not closed inside the value is text.
    let open = "<x-a b=\"c {{ d\" e='}}'>";
    let facts = read(open);
    let given = &facts
        .calls
        .first()
        .unwrap()
        .arguments
        .first()
        .unwrap()
        .value;
    let Kind::Text(text) = &given.kind else {
        panic!("{given:?}")
    };
    assert_eq!((text.quote, text.value()), (Quote::Double, Some("c {{ d")));
    assert_eq!(facts.strings.first().unwrap().text.value(), Some("c {{ d"));
}

#[test]
fn a_component_tag_that_is_never_closed_runs_to_the_end() {
    assert_eq!(errors("<x-a b=\"c"), [("syntax", "<x-a")]);
    assert_eq!(errors("<x-a {{ $b"), [("syntax", "{{"), ("syntax", "<x-a")]);
    assert_eq!(
        errors("<x-a @class(['b']"),
        [("syntax", "("), ("syntax", "<x-a")]
    );
    assert_eq!(errors("<x-a b ="), [("syntax", "<x-a")]);
    assert_eq!(errors("a</x-a"), [("syntax", "</x-")]);
    assert_eq!(shown("a</x-a"), ["a"]);
}

#[test]
fn a_closing_tag_and_a_slot_are_read_as_tags() {
    let source = "<x-card><x-slot:title>T</x-slot><x:b/></x-card>";
    assert_eq!(
        calls(source),
        [
            call(CallKind::Element, "x-card", "<x-card>"),
            call(CallKind::Element, "x-slot:title", "<x-slot:title>"),
            call(CallKind::Element, "x:b", "<x:b/>"),
        ]
    );
    assert_eq!(shown(source), ["T"]);
    assert_eq!(read("<x-a / b>").calls.first().unwrap().arguments.len(), 2);
}

#[test]
fn the_facts_of_each_part_keep_their_places_among_the_others() {
    let source = "{{ fn() => 1 }}{{ f(fn() => g('a')) }}@php #[A('b')] function h() {} @endphp @php #[B('c')] #[E('d')] function i() {} @endphp";
    let facts = read(source);
    let within: Vec<_> = facts.calls.iter().map(|call| call.within).collect();
    assert_eq!(within, [None, Some(1)]);
    let places: Vec<_> = facts
        .strings
        .iter()
        .map(|literal| (literal.position, literal.within))
        .collect();
    assert_eq!(
        places,
        [
            (Position::Argument { call: 1, index: 0 }, Some(1)),
            (
                Position::Attribute {
                    attribute: 0,
                    index: 0
                },
                Some(2)
            ),
            (
                Position::Attribute {
                    attribute: 1,
                    index: 0
                },
                Some(3)
            ),
            (
                Position::Attribute {
                    attribute: 2,
                    index: 0
                },
                Some(3)
            ),
        ]
    );
    let attributes: Vec<_> = facts
        .attributes
        .iter()
        .map(|attribute| attribute.within)
        .collect();
    assert_eq!(attributes, [Some(2), Some(3), Some(3)]);
    let declarations: Vec<_> = facts
        .declarations
        .iter()
        .map(|declared| declared.within)
        .collect();
    assert_eq!(declarations, [None, None, None, None]);
}

#[test]
fn everything_a_part_says_is_where_the_template_has_it() {
    let source = "é\n@php\nnamespace N;\nuse A\\B;\nclass C extends D { function e() { return [f(...$g) => \"h{$i}\"]; throw $j; } }\n@endphp";
    let facts = read(source);
    let declared = written(source, &facts.declarations, |declared| declared.at);
    assert_eq!(
        declared.get(1).copied(),
        Some("class C extends D { function e() { return [f(...$g) => \"h{$i}\"]; throw $j; } }")
    );
    let parent = facts.declarations.get(1).unwrap().parents.first().unwrap();
    assert_eq!(parent.at.text(source), Some("D"));
    assert_eq!(
        written(source, &facts.imports, |import| import.at),
        ["A\\B"]
    );
    let exits = written(source, &facts.exits, |exit| exit.at);
    assert_eq!(exits, ["return [f(...$g) => \"h{$i}\"];", "throw $j;"]);
    let returned = facts.exits.first().unwrap().value.as_ref().unwrap();
    let Kind::Array(elements) = &returned.kind else {
        panic!()
    };
    let element = elements.first().unwrap();
    assert_eq!(element.at.text(source), Some("f(...$g) => \"h{$i}\""));
    let key = element.key.as_ref().unwrap();
    assert_eq!(key.at.text(source), Some("f(...$g)"));
    let Kind::Text(text) = &element.value.kind else {
        panic!()
    };
    let Some(Piece::Expression(inserted)) = text.pieces.get(1) else {
        panic!()
    };
    assert_eq!(inserted.text(source), Some("$i"));
    let call = facts.calls.first().unwrap();
    assert_eq!(
        call.arguments.first().unwrap().value.at.text(source),
        Some("$g")
    );
    let literal = facts.strings.get(1).unwrap();
    let Some(Piece::Expression(inserted)) = literal.text.pieces.get(1) else {
        panic!()
    };
    assert_eq!(inserted.text(source), Some("$i"));
    assert_eq!((call.at.position.line, call.at.position.column), (5, 44));
    assert!(facts.exits.get(1).unwrap().value.is_some());
}

#[test]
fn the_directives_blade_knows_are_in_order() {
    let mut sorted = known::DIRECTIVES.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted, known::DIRECTIVES);
    assert!(
        known::DIRECTIVES
            .iter()
            .all(|name| name.chars().all(|c| c.is_ascii_lowercase()))
    );
}

#[test]
fn every_kind_of_tag_is_closed_where_it_ends() {
    assert_eq!(
        calls("<x-a b=c>d</x:a>"),
        [call(CallKind::Element, "x-a", "<x-a b=c>")]
    );
    assert_eq!(shown("<x-a b=c>d</x:a>e"), ["d", "e"]);
}

#[test]
fn what_a_marker_is_given_is_where_its_target_has_it() {
    let source = "@lang('x', 'y') <x-a b c=\"{{ 'd' }}\" :e=\"'f'\" />";
    let facts = read(source);
    let found: Vec<_> = (facts.strings.iter())
        .map(|literal| {
            (
                literal.at.text(source).unwrap(),
                literal.position,
                literal.partial,
            )
        })
        .collect();
    let at = |call, index| Position::Argument { call, index };
    assert_eq!(
        found,
        [
            ("'x'", at(0, 0), false),
            ("'y'", at(0, 1), false),
            ("'d'", at(1, 1), true),
            ("'f'", at(1, 2), false),
        ]
    );
}

#[test]
fn a_part_takes_up_where_the_parts_before_it_end() {
    let source =
        "{{ fn() => 1 }} @php function f() { return g(); } @endphp {{ fn() => fn() => $a->h() }}";
    let facts = read(source);
    let declared: Vec<_> = facts
        .declarations
        .iter()
        .map(|declared| declared.within)
        .collect();
    assert_eq!(declared, [None, None, None, Some(2)]);
    let exits: Vec<_> = facts.exits.iter().map(|exit| exit.within).collect();
    assert_eq!(exits, [Some(0), Some(1), Some(2), Some(3)]);
    let call = facts.calls.last().unwrap();
    assert_eq!(call.on.and_then(|on| on.text(source)), Some("$a"));
    assert_eq!(call.within, Some(3));
}

#[test]
fn an_attribute_is_where_the_template_has_it() {
    let source = "a @php #[A('b')] function c() {} @endphp";
    let facts = read(source);
    let attribute = facts.attributes.first().unwrap();
    assert_eq!(attribute.at.text(source), Some("A('b')"));
    let given = attribute.arguments.first().unwrap();
    assert_eq!(given.value.at.text(source), Some("'b'"));
}

#[test]
fn no_directive_is_read_in_the_arguments_of_one_that_is_text() {
    let source = "@media (a @if($b) {{ f() }}) @if($c)";
    assert_eq!(
        calls(source),
        [
            call(CallKind::Function, "f", "f()"),
            directive("if", "@if($c)"),
        ]
    );
    assert_eq!(shown(source), ["@media (a @if($b) ", ") "]);
}

#[test]
fn the_arguments_of_a_directive_blade_does_not_know_reach_a_kilobyte() {
    let within = format!("@a('{}')", "b".repeat(FURTHEST - 4));
    assert_eq!(calls(&within).len(), 1);
    let further = format!("@a('{}')", "b".repeat(FURTHEST - 3));
    assert_eq!(calls(&further), []);
    let known = format!("@if('{}')", "b".repeat(FURTHEST));
    assert_eq!(calls(&known).len(), 1);
}

#[test]
fn a_template_full_of_what_is_never_closed_is_read_in_one_pass() {
    // A directive Blade does not know is searched a kilobyte further each
    // time, so it is repeated less often. The `@verbatim` that is never
    // closed runs to the end, and the HTML in it is one more element, whose
    // tag is never closed either.
    for (opening, often, most) in [
        ("@{{ ", 200_000, 1),
        ("@{!! ", 200_000, 1),
        ("<x-a b=\"{{ ", 200_000, 1),
        ("<p b=\"{{ ", 200_000, 1),
        ("<p b=\"@{{ ", 200_000, 1),
        ("<p b=\"@verbatim ", 200_000, 2),
        ("@a( ", 10_000, 1),
    ] {
        let source = opening.repeat(often);
        let facts = read(&source);
        assert!(facts.calls.len() <= most, "{opening}");
    }
}

#[test]
fn what_is_joined_and_chosen_is_where_the_template_has_it() {
    let source = "é\n@lang($a ? 'x' . $b : 'y')";
    let facts = read(source);
    let given = &facts
        .calls
        .first()
        .unwrap()
        .arguments
        .first()
        .unwrap()
        .value;
    let Kind::Choice(values) = &given.kind else {
        panic!("{given:?}")
    };
    assert_eq!(
        written(source, values, |value| value.at),
        ["'x' . $b", "'y'"]
    );
    assert_eq!(joined(source, values.first().unwrap()), ["'x'", "$b"]);
}

#[test]
fn a_name_is_bound_where_the_template_has_it() {
    let source = "é {{ fn() => 1 }} @php function f() { [$a] = ['b']; } @endphp\n@foreach ($items as $item) @endforeach";
    let facts = read(source);
    assert_eq!(
        written(source, &facts.bindings, |bound| bound.at),
        ["$a", "$item"]
    );
    let within: Vec<_> = facts.bindings.iter().map(|bound| bound.within).collect();
    assert_eq!(within, [Some(1), None]);
    let value = facts
        .bindings
        .first()
        .and_then(|bound| bound.value.as_ref());
    assert_eq!(value.and_then(|value| value.at.text(source)), Some("'b'"));
}

#[test]
fn a_parameter_is_where_the_template_has_it_and_of_its_own_function() {
    let source = "é @php function g($x = 'y', $z = $x) { $w = $x; return [h($x)]; } @endphp {{ fn($a) => f([$a => $a], $a . 'b', $a ?: 1, k: $a) }} {{ fn($v) => #[A($v)] fn() => $v }}";
    let facts = read(source);
    let parameters = &facts.declarations[1].parameters;
    assert_eq!(parameters[0].at.text(source), Some("$a"));
    let first = &facts.declarations[0].parameters[0];
    assert_eq!(first.at.text(source), Some("$x = 'y'"));
    let default = first
        .default
        .as_ref()
        .and_then(|value| value.at.text(source));
    assert_eq!(default, Some("'y'"));
    let returned = facts.exits[0].value.as_ref().map(|value| &value.kind);
    let Some(Kind::Array(elements)) = returned else {
        panic!("{returned:?}")
    };
    assert_eq!(elements[0].value.kind, Kind::Call);
    let call = facts
        .calls
        .iter()
        .find(|call| call.name.as_deref() == Some("h"))
        .unwrap();
    let x = Kind::Parameter {
        declaration: 0,
        index: 0,
    };
    assert_eq!(call.arguments[0].value.kind, x);
    let call = facts
        .calls
        .iter()
        .find(|call| call.name.as_deref() == Some("f"))
        .unwrap();
    let a = Value {
        at: call.arguments[3].value.at,
        kind: Kind::Parameter {
            declaration: 1,
            index: 0,
        },
    };
    assert_eq!(call.arguments[3].value, a);
    let Kind::Array(elements) = &call.arguments[0].value.kind else {
        panic!()
    };
    assert_eq!(elements[0].value.kind, a.kind);
    assert_eq!(elements[0].key.as_ref().map(|key| &key.kind), Some(&a.kind));
    let Kind::Joined(parts) = &call.arguments[1].value.kind else {
        panic!()
    };
    assert_eq!(parts[0].kind, a.kind);
    let Kind::Choice(sides) = &call.arguments[2].value.kind else {
        panic!()
    };
    assert_eq!(sides[0].kind, a.kind);
    assert_eq!(call.arguments[3].value.at.text(source), Some("$a"));
    let default = facts.declarations[0].parameters[1].default.as_ref();
    assert_eq!(default.map(|value| &value.kind), Some(&x));
    let bound = facts.bindings[0].value.as_ref();
    assert_eq!(bound.map(|value| &value.kind), Some(&x));
    let v = Kind::Parameter {
        declaration: 2,
        index: 0,
    };
    let exits: Vec<_> = facts
        .exits
        .iter()
        .filter_map(|exit| exit.value.as_ref())
        .collect();
    assert_eq!(exits.last().map(|value| &value.kind), Some(&v));
    let attribute = facts.attributes.last().unwrap();
    assert_eq!(attribute.arguments[0].value.kind, v);
}
