//! Comments, those of PHP and those of Blade, where text is stepped over.

use super::*;

/// The names of the calls in `source`, which has no error.
fn names(source: &str) -> Vec<String> {
    let facts = read(source);
    assert_eq!(facts.errors, [], "{source}");
    facts
        .calls
        .into_iter()
        .filter_map(|call| call.name)
        .collect()
}

#[test]
fn a_quote_or_a_bracket_in_a_comment_of_the_arguments_is_no_php() {
    for comment in [
        "// the control's name\n",
        "// the \"control\r",
        "// (\r\n",
        "// ) ]\n",
        "# it's )\n",
        "#\n",
        "/* it's ) */",
        "/** ( \" */",
        "/*/ ' */",
        "// a / * ' ? >\n",
    ] {
        let source = format!("@props(['name', {comment} 'size' => f()])\nx {{{{ g() }}}} y");
        assert_eq!(names(&source), ["props", "f", "g"], "{source}");
        assert_eq!(shown(&source), ["\nx ", " y"], "{source}");
        let other = format!("@own('a' {comment}, f()) x");
        assert_eq!(names(&other), ["own", "f"], "{other}");
        assert_eq!(shown(&other), [" x"], "{other}");
    }
}

#[test]
fn an_attribute_and_a_division_are_no_comments() {
    assert_eq!(names("@if(f(#[A(')')] fn() => 1)) x"), ["if", "f"]);
    assert_eq!(shown("@if(f(#[A(')')] fn() => 1)) x"), [" x"]);
    assert_eq!(names("@if($a / f(1) / 2) it's"), ["if", "f"]);
    assert_eq!(names("@if('//' . f('/*', '#')) it's"), ["if", "f"]);
}

#[test]
fn a_heredoc_and_a_shell_command_in_the_arguments_are_strings() {
    assert_eq!(names("@if(f(<<<A\nit's ) (\nA)) x"), ["if", "f"]);
    assert_eq!(names("@if(f(`it's )`)) x"), ["if", "f"]);
}

#[test]
fn a_line_comment_ends_at_a_closing_tag_too() {
    let source = "@if($a // it's ?>\n) x {{ f() }}";
    let facts = read(source);
    assert_eq!(
        calls(source).first(),
        Some(&directive("if", "@if($a // it's ?>\n)"))
    );
    assert_eq!(facts.calls.last().unwrap().name.as_deref(), Some("f"));
    assert_eq!(shown(source).last(), Some(&" x "));
}

#[test]
fn a_loop_is_split_at_no_as_in_a_comment() {
    let source = "@foreach($a /* as $x */ // as $y\n as $b)";
    let facts = read(source);
    let list = &facts.calls.first().unwrap().arguments;
    assert_eq!(written(source, list, |given| given.value.at), ["$a"]);
    assert_eq!(written(source, &facts.bindings, |bound| bound.at), ["$b"]);
    for (source, list) in [
        ("@foreach($a?->as as $b)", "$a?->as"),
        ("@foreach($a -> /* it */ as as $b)", "$a -> /* it */ as"),
        ("@foreach([1, 2] as $b)", "[1, 2]"),
        (
            "@foreach([function () { foreach ($c as $d) {} }] as $b)",
            "[function () { foreach ($c as $d) {} }]",
        ),
        ("@foreach(#[A] fn() => 1 as $b)", "#[A] fn() => 1"),
    ] {
        let facts = read(source);
        let given = &facts.calls.first().unwrap().arguments;
        assert_eq!(written(source, given, |given| given.value.at), [list]);
    }
}

#[test]
fn a_comment_of_blade_between_attributes_gives_nothing() {
    let source = "<x-a one=\"1\" {{-- it's :two=\"f()\" > --}} :three=\"g()\"{{----}}/>{{ h() }}";
    let facts = read(source);
    assert_eq!(names(source), ["x-a", "g", "h"]);
    let element = facts.calls.first().unwrap();
    let given: Vec<_> = element
        .arguments
        .iter()
        .map(|given| given.name.as_deref())
        .collect();
    assert_eq!(given, [Some("one"), Some("three")]);
    assert_eq!(
        element.at.text(source),
        Some("<x-a one=\"1\" {{-- it's :two=\"f()\" > --}} :three=\"g()\"{{----}}/>")
    );
    assert_eq!(facts.calls[1].at.text(source), Some("g()"));
    assert_eq!(facts.calls[2].at.text(source), Some("h()"));
}

#[test]
fn a_comment_of_blade_gives_nothing_wherever_it_stands() {
    for (source, found) in [
        ("<x-a b=\"c {{-- \"f()\" --}} d\"/>", &["x-a"][..]),
        ("<x-a b=\"c {{-- f() --}} {{ g() }}\"/>", &["x-a", "g"]),
        ("<x-a :b=\"$c {{-- \"f()\" --}} + g()\"/>", &["x-a", "g"]),
        ("<x-a b={{-- > --}}c/>", &["x-a"]),
        ("</x-a {{-- > f() --}}>{{ g() }}", &["g"]),
        ("{{ $a {{-- f() }} --}} . g() }}", &["g"]),
        ("{!! $a {{-- f() !!} --}} . g() !!}", &["g"]),
        ("@if($a {{-- it's f() ) --}} && g())", &["if", "g"]),
        ("@if {{-- it's --}} ($a && g())", &["if", "g"]),
        ("@foreach(g() {{-- as $x --}} as $a)", &["foreach", "g"]),
        ("@php(g({{-- it's ) --}}))", &["g"]),
        ("<?php g({{-- ?> it's --}}); ?>", &["g"]),
        ("@{{ {{-- }} --}} f() }}{{ g() }}", &["g"]),
        ("@{{-- f() --}} {{ g() }}", &["g"]),
        ("{{-- @php --}} {{ g() }} {{-- @endphp --}}", &["g"]),
    ] {
        assert_eq!(names(source), found, "{source}");
    }
}

#[test]
fn what_is_read_around_a_comment_of_blade_is_where_the_template_has_it() {
    let source = "é{{-- 1 --}}@lang({{-- 2 --}}'a{{-- 3 --}}b'{{-- 4 --}}, $c){{-- 5 --}}\n d";
    let facts = read(source);
    let call = facts.calls.first().unwrap();
    assert_eq!(
        call.at.text(source),
        Some("@lang({{-- 2 --}}'a{{-- 3 --}}b'{{-- 4 --}}, $c)")
    );
    let given = &call.arguments[0].value;
    assert_eq!(given.at.text(source), Some("'a{{-- 3 --}}b'"));
    let Kind::Text(text) = &given.kind else {
        panic!("{given:?}")
    };
    assert_eq!(text.value(), Some("ab"));
    assert_eq!(call.arguments[1].value.at.text(source), Some("$c"));
    let last = facts.strings.last().unwrap();
    assert_eq!(
        (last.at.text(source), last.at.position.line),
        (Some("\n d"), 1)
    );
    assert_eq!(shown(source), ["é", "\n d"]);
}

#[test]
fn text_is_on_its_own_on_each_side_of_a_comment() {
    assert_eq!(
        shown("a{{-- b --}}c{{-- d --}}{{-- e --}} {{-- f --}}g"),
        ["a", "c", "g"]
    );
    assert_eq!(shown("{{-- a --}}b{{-- c --}}"), ["b"]);
    assert_eq!(shown("{{-- a --}}"), [""; 0]);
    let source = "@{{ a {{-- b --}} c }} d";
    assert_eq!(shown(source), ["@{{ a ", " c }} d"]);
}

#[test]
fn a_part_of_the_text_is_told_apart_from_the_comments_at_its_ends() {
    let source = "{{--1--}}ab{{--2--}}cd{{--3--}}";
    let template = Template::of(source);
    assert_eq!(template.text(), "abcd");
    let pieces = |part| {
        let pieces = template.pieces(part).map(|piece| &template.text()[piece]);
        pieces.collect::<Vec<_>>()
    };
    assert_eq!(pieces(0..4), ["ab", "cd"]);
    assert_eq!(pieces(0..2), ["ab"]);
    assert_eq!(pieces(2..4), ["cd"]);
    assert_eq!(pieces(1..3), ["b", "c"]);
    let at = |part| template.locate(part).text(source);
    assert_eq!(at(0..4), Some("ab{{--2--}}cd"));
    assert_eq!(at(0..2), Some("ab"));
    assert_eq!(at(2..4), Some("cd"));
}

#[test]
fn a_block_that_is_set_aside_keeps_its_comments() {
    let verbatim = "@verbatim a {{-- b --}} @endverbatim";
    assert_eq!(shown(verbatim), [" a {{-- b --}} "]);
    let source = "@php $a = '{{-- b --}}'; @endphp {{-- c --}}";
    let facts = read(source);
    assert_eq!(facts.strings[0].text.value(), Some("{{-- b --}}"));
    assert_eq!(facts.errors, []);
    assert_eq!(
        shown("@VERBATIM {{-- b --}} @endverbatim"),
        [" {{-- b --}} "]
    );
    // What only looks like one sets nothing aside.
    for (source, text) in [
        ("@@verbatim {{-- b --}} @endverbatim", "@@verbatim "),
        ("a@verbatim {{-- b --}} @endverbatim", "a@verbatim "),
        ("_@php {{-- b --}} @endphp", "_@php "),
        ("@phpunit {{-- b --}} @endphp", "@phpunit "),
        ("@verbati {{-- b --}} @endverbatim", "@verbati "),
    ] {
        assert_eq!(shown(source)[0], text, "{source}");
        // A comment that was kept would be read as one that is not closed.
        assert_eq!(errors(source), [], "{source}");
    }
    assert_eq!(names("@php(f({{-- ' --}})) @endphp"), ["f"]);
    assert_eq!(names("@php (f({{-- ' --}})) @endphp"), ["f"]);
}

#[test]
fn a_block_that_is_never_closed_has_its_comments_taken_out() {
    // The first close ends a block, in a comment too, as Blade reads it.
    let source = "@verbatim a {{-- @endverbatim --}} b";
    assert_eq!(shown(source), [" a {{-- ", " --}} b"]);
    let source = "@endverbatim @verbatim a {{-- b --}}";
    assert_eq!(errors(source), [("syntax", "@verbatim")]);
    assert_eq!(shown(source), ["@endverbatim ", " a "]);
}

#[test]
fn a_comment_that_is_never_closed_is_none() {
    assert_eq!(names("{{ f('{{--') }} {{ g() }}"), ["f", "g"]);
    assert_eq!(errors("{{-- a --}} b {{-- c"), [("syntax", "{{--")]);
    assert_eq!(errors("a {{--}} b"), [("syntax", "{{--")]);
}

#[test]
fn a_template_full_of_comments_is_read_in_one_pass() {
    for (part, last) in [
        ("{{----}}", ""),
        ("{{-- ", "--}}"),
        ("{{-- ", ""),
        ("@php ", ""),
        ("@verbatim ", ""),
        ("@{{ {{----}}", ""),
        ("{{ {{----}}", ""),
        ("@if({{----}}", ""),
        ("<x-a {{----}}", ""),
        ("@if(/* ", ""),
        ("@if(// ?>", ""),
    ] {
        let source = format!("{}{last}", part.repeat(100_000));
        assert!(read(&source).calls.len() <= 1, "{part}");
    }
}

#[test]
fn a_comment_that_nothing_closes_holds_only_what_the_template_has() {
    for (source, held) in [
        ("@php(/* a", " a"),
        ("@php($a // b", " b"),
        ("@php($a # b", " b"),
        ("@if(/** c", " c"),
        ("@for(/* d", " d"),
        ("@foreach($a /* e", " e"),
        ("@php /* f", " f"),
        ("@php(/*", ""),
        ("@php(/* g */", " g "),
    ] {
        let facts = read(source);
        let comments: Vec<&str> = facts
            .comments
            .iter()
            .map(|comment| comment.text.as_str())
            .collect();
        assert_eq!(comments, [held], "{source}");
        let at = facts.comments.first().unwrap().at;
        let written = source.get(at.range()).unwrap();
        assert!(written.contains(held), "{source}");
    }
}
