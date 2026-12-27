//! Blocks of PHP that are halves of statements.

use super::*;
use crate::blade::halves::{Half, of};

/// Each part of the block with `code`: what is written before it, itself and
/// what is written after it.
fn around(code: &str) -> Vec<(String, &str, String)> {
    let written = |part: Half| {
        let after = part.after.trim_end().to_owned();
        (part.before, code.get(part.code).unwrap(), after)
    };
    of(code).into_iter().map(written).collect()
}

#[test]
fn what_a_block_takes_from_the_others_is_written_around_it() {
    for (code, before, after) in [
        ("f();", "", ""),
        ("if ($a):", "", "endif;"),
        ("elseif ($a):", "if (1):", "endif;"),
        ("else:", "if (1):", "endif;"),
        ("endif;", "if (1):", ""),
        ("if ($a): else:", "", "endif;"),
        ("if ($a): f(); endif;", "", ""),
        ("if ($a): while ($b): endwhile;", "", "endif;"),
        ("while ($a):", "", "endwhile;"),
        ("endwhile;", "while (1):", ""),
        ("for (;;):", "", "endfor;"),
        ("endfor;", "for (;;):", ""),
        ("foreach ($a as $b):", "", "endforeach;"),
        ("endforeach;", "foreach ([] as $_):", ""),
        ("declare(ticks=1):", "", "enddeclare;"),
        ("enddeclare;", "declare(ticks=1):", ""),
        ("switch ($a):", "", "endswitch;"),
        ("switch ($a): case 1: f(); default:", "", "endswitch;"),
        ("endswitch;", "switch (1):", ""),
        ("break; case 1:", "switch (1) { case 1:", "}"),
        ("default: f(); }", "switch (1) { case 1:", ""),
        ("default: f(); endswitch;", "switch (1): case 1:", ""),
        ("if ($a) {", "", "}"),
        ("if ($a) { f(); }", "", ""),
        ("$a = [1]; if ($b):", "", "endif;"),
        ("}", "{", ""),
        ("} else {", "if (1) {", "}"),
        ("} elseif ($a) {", "if (1) {", "}"),
        ("} } else {", "if (1) { {", "}"),
        ("endforeach; endif;", "if (1): foreach ([] as $_):", ""),
        ("if ($a) { foreach ($b as $c):", "", "endforeach; }"),
        ("try {", "", "} finally {}"),
        ("} catch (E $e) {", "try {", "}"),
        ("} finally {", "try {", "}"),
        ("do {", "", "} while (1);"),
        ("} while ($a);", "do {", ""),
        ("} while ($a)", "do {", ""),
        ("} while ($a) {", "{", "}"),
        ("function f() {", "", "}"),
        ("$a = function () {", "", "};"),
        ("$a = function &($b) use ($c): int {", "", "};"),
        ("f(function () {", "", "} );"),
        ("f([1, function () { if ($a):", "", "endif; } ] );"),
        ("};", "{", ""),
        // A member may have the name of anything.
        ("$a->if($b)->endif; A::else(); A::DEFAULT;", "", ""),
        // `?>` ends a statement, so nothing closes these.
        ("f(", "", ""),
        ("if ($a", "", ""),
        // What does not fit what is open is left as it is.
        ("if ($a): }", "", "endif;"),
        ("if ($a) { endif;", "", "}"),
        ("f(] }", "", ""),
        ("f())", "", ""),
        ("f()]", "", ""),
    ] {
        let expected = (before.to_owned(), code, after.to_owned());
        assert_eq!(around(code), [expected], "{code}");
        assert!(of(code).iter().all(|part| part.known), "{code}");
    }
}

#[test]
fn what_follows_a_closure_that_was_given_to_a_call_is_a_part_of_its_own() {
    for (code, parts) in [
        (
            "f(); }, $a); g();",
            vec![("{", "f(); }", ""), ("__blade( 0", ", $a); g();", "")],
        ),
        ("}]);", vec![("{", "}", ""), ("__blade( [ 0", "]);", "")]),
        ("}); }", vec![("{", "}", ""), ("{ __blade( 0", "); }", "")]),
        (
            "}, function () {",
            vec![("{", "}", ""), ("__blade( 0", ", function () {", "} );")],
        ),
        (
            "}) . f([function () {",
            vec![
                ("{", "}", ""),
                ("__blade( __blade( 0", ") . f([function () {", "} ] ) );"),
            ],
        ),
        // The `;` of a closure does not end the call it is given to, and that
        // of the statement does.
        (
            "}, function () { f(); }, $a);",
            vec![
                ("{", "}", ""),
                ("__blade( 0", ", function () { f(); }, $a);", ""),
            ],
        ),
        (
            "}); $a = function () {",
            vec![
                ("{", "}", ""),
                ("__blade( 0", "); $a = function () {", "};"),
            ],
        ),
        (
            "})) {",
            vec![("{", "}", ""), ("__blade( __blade( 0", ")) {", "}")],
        ),
        (
            "}, $a); }); if ($b):",
            vec![
                ("{", "}", ""),
                ("{ __blade( 0", ", $a); }", ""),
                ("__blade( 0", "); if ($b):", "endif;"),
            ],
        ),
    ] {
        let parts: Vec<_> = (parts.into_iter())
            .map(|(before, part, after)| (before.to_owned(), part, after.to_owned()))
            .collect();
        assert_eq!(around(code), parts, "{code}");
        let known: Vec<_> = of(code).iter().map(|part| part.known).collect();
        assert_eq!(known.iter().filter(|known| **known).count(), 1, "{code}");
    }
    let source = "<?php f(g(function () { ?>a<?php h(); }, i()), j('k')); l(); ?>";
    let names: Vec<_> = calls(source).into_iter().map(|(_, name, _)| name).collect();
    assert_eq!(names, ["f", "g", "h", "i", "j", "l"]);
    assert_eq!(errors(source), []);
}

#[test]
fn a_call_that_is_in_no_block_is_none_and_its_strings_are_of_nothing() {
    let source = "<?php f(function () { ?>a<?php }, __blade('b'), c: 'd'); ?>";
    let names: Vec<_> = calls(source).into_iter().map(|(_, name, _)| name).collect();
    assert_eq!(names, ["f", "__blade"]);
    let positions: Vec<_> = (read(source).strings.iter())
        .map(|literal| literal.position)
        .collect();
    let given = Position::Argument { call: 1, index: 0 };
    assert_eq!(positions, [Position::Output, given, Position::Other]);
}

#[test]
fn a_method_of_what_a_call_in_another_block_gives_is_a_call() {
    let source = "<?php f(function () { ?>a<?php })->g('b'); ?>";
    let names: Vec<_> = calls(source).into_iter().map(|(_, name, _)| name).collect();
    assert_eq!(names, ["f", "g"]);
    let given = Position::Argument { call: 1, index: 0 };
    assert_eq!(read(source).strings[1].position, given);
}

#[test]
fn half_of_a_statement_is_no_error_and_what_php_does_not_read_is() {
    for source in [
        "<?php if ($a): // b ?>c<?php endif; ?>",
        "<?php if ($a) { ?>c<?php } # d",
        "@php foreach ($a as $b) { @endphp c @php } @endphp",
        "<?php if ($a): ?>b @else c @endif",
        "@foreach ($a as $b) <?php if ($b) break; ?> @endforeach",
        "<?= f(function () { ?>a<?php }) ?>",
        "<p a=\"<?php if ($a): ?>b<?php endif; ?>\" <?php if ($a): ?>c<?php endif; ?>>",
    ] {
        assert_eq!(errors(source), [], "{source}");
    }
    for source in [
        "<?php if ($a: ?>",
        "<?php f( ?>",
        "<?php f() g(); ?>",
        "<?php } f() g(); ?>",
        "<?php if ($a): f() g(); ?>",
        "@php } f() g(); @endphp",
        "<?= ?>",
        "<p a=\"<?php f() g(); ?>\">",
    ] {
        assert!(!errors(source).is_empty(), "{source}");
    }
}

#[test]
fn a_loop_from_before_a_block_binds_nothing_in_it() {
    let facts = read("<?php f(); endforeach; g($a = 1); ?>");
    let bound: Vec<_> = (facts.bindings.iter())
        .map(|binding| binding.name.as_str())
        .collect();
    assert_eq!(bound, ["a"]);
    assert_eq!(facts.errors, []);
}

#[test]
fn many_halves_in_one_block_are_read_in_one_pass() {
    for opening in ["if (", "function () ", "{ ", "} ", "}, ", "case 1: "] {
        let code = opening.repeat(200_000);
        let written: usize = (of(&code).iter())
            .map(|part| part.before.len() + part.after.len())
            .sum();
        assert!(written < code.len() * 4, "{opening}");
    }
}
