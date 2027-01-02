//! What the vectors cannot hold: sources that are generated, the tree, and
//! what a source weighs.

use super::*;
use crate::testing::shape;

/// How often something is repeated to find a reader that calls itself once
/// for each.
const OFTEN: usize = 10_000;

/// Runs `work` on a stack that is enough for the frames of a debug build at
/// the weight a source may have, and not for one frame each time something is
/// repeated [`OFTEN`].
fn on_a_small_stack<Answer: Send>(work: impl FnOnce() -> Answer + Send) -> Answer {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(6 * 1024 * 1024)
            .spawn_scoped(scope, work)
            .unwrap()
            .join()
            .unwrap()
    })
}

/// `pattern` with everything between its angles repeated.
fn many(pattern: &str, often: usize) -> String {
    let parts = pattern.split(['‹', '›']).enumerate();
    let part = |(place, part): (usize, &str)| part.repeat(if place % 2 == 0 { 1 } else { often });
    parts.map(part).collect()
}

#[test]
fn what_lies_side_by_side_may_go_on_for_ever() {
    for repeated in [
        "‹f();›",
        "‹f()\n›",
        "‹function f() {}›",
        "a = [‹1, ›]",
        "a = [‹-1, ›]",
        "a = {‹a: b, ›}",
        "a = {‹a: {b: c}, ›}",
        "a‹.b›",
        "a‹.b()›",
        "a‹?.b()›",
        "a‹?.[b]›",
        "a‹[b]›",
        "a‹()›",
        "a‹!›",
        "a‹`b`›",
        "a‹ as b›",
        "a‹ + b›",
        "a‹ && b›",
        "class A { #a; b() { this‹.#a› } }",
        "a‹ ?? b›",
        "a = `‹${b}›`",
        "‹a, ›b",
        "‹if (a) { b } else { c } ›",
        "a = <a>‹<b>{c}</b>›</a>",
        "a = <a ‹b={c} › />",
        "a = <a‹.b› />",
        "let a: A‹[]›",
        "let a: A‹ | B›",
        "let a: A‹.B›",
        "let a: [‹A<B>, ›]",
        "import A = B‹.C›",
        "switch (a) { ‹case b: c; ›}",
        "class A { ‹b() {} ›}",
        "‹@a ›class B {}",
        "‹/** Documented. */ ›",
    ] {
        let source = many(repeated, OFTEN);
        let facts = on_a_small_stack(|| read(&source, Dialect::Tsx));
        assert_eq!(facts.errors, [], "{repeated}");
    }
}

#[test]
fn what_nests_for_ever_is_an_error() {
    for repeated in [
        "‹(›a‹)›",
        "a = ‹[›a‹]›",
        "a = ‹{a:›a‹}›",
        "‹{›a‹}›",
        "‹a(›a‹)›",
        "‹a[›a‹]›",
        "a = ‹`${›a‹}`›",
        "‹!›a",
        "‹- ›a",
        "‹typeof ›a",
        "‹new ›a",
        "‹a => ›a",
        "‹a = ›a",
        "‹a ? b : ›a",
        "‹a ** ›a",
        "‹if (a) ›b",
        "‹if (a) b; else ›b",
        "‹for (;;) ›b",
        "‹a: ›b",
        "‹do ›a; ‹while(b);›",
        "let a: ‹A<›b‹>›",
        "let a: ‹keyof ›b",
        "let a: ‹() => ›b",
        "let a: ‹a extends b ? c : ›b",
        "a = ‹<a>›b‹</a>›",
        "a = ‹<a b=›{c}‹></a>›",
        "let ‹{a: ›b‹}› = c",
        "namespace a‹.b› {}",
        "‹function a() {›b‹}›",
        "‹class a extends ›b‹ {}›",
    ] {
        let source = many(repeated, OFTEN);
        let facts = on_a_small_stack(|| read(&source, Dialect::Tsx));
        assert_eq!(
            facts.errors.first().map(|error| error.kind),
            Some(ErrorKind::NestingTooDeep),
            "{repeated}"
        );
    }
}

#[test]
fn a_template_is_read_in_a_loop_and_bounds_its_expressions() {
    let read = |source: String| on_a_small_stack(move || read(&source, Dialect::Vue));
    let nested = many("<template>‹<a>›‹</a>›</template>", OFTEN);
    let facts = read(nested);
    assert_eq!((facts.calls.len(), facts.errors.len()), (OFTEN, 0));
    let deep = many(
        "<template><a :b=\"‹[›‹]›\" @c=\"‹!›d\" />{{ ‹(›e }}</template>",
        OFTEN,
    );
    let kinds: Vec<_> = read(deep).errors.iter().map(|error| error.kind).collect();
    assert_eq!(kinds, [ErrorKind::NestingTooDeep; 3]);
}

#[test]
fn the_name_of_a_file_says_its_language() {
    for (name, dialect) in [
        ("a.js", Some(Dialect::JavaScript)),
        ("a.jsx", Some(Dialect::JavaScript)),
        ("a.mjs", Some(Dialect::JavaScript)),
        ("a.cjs", Some(Dialect::JavaScript)),
        ("a.ts", Some(Dialect::TypeScript)),
        ("a.mts", Some(Dialect::TypeScript)),
        ("a.cts", Some(Dialect::TypeScript)),
        ("a.tsx", Some(Dialect::Tsx)),
        ("a.d.ts", Some(Dialect::Declarations)),
        ("a.d.mts", Some(Dialect::Declarations)),
        ("d.ts", Some(Dialect::TypeScript)),
        ("a/d.ts", Some(Dialect::TypeScript)),
        ("a/b.c/d.vue", Some(Dialect::Vue)),
        ("a.css", None),
        ("ts", None),
    ] {
        assert_eq!(Dialect::of(name), dialect, "{name}");
    }
}

#[test]
fn declarations_need_no_value() {
    let source = "export const a: string;";
    assert_eq!(read(source, Dialect::Declarations).errors, []);
    assert_eq!(read(source, Dialect::TypeScript).errors.len(), 1);
}

#[test]
fn each_tree_is_there_for_what_the_facts_leave_out() {
    let source = "<script>\nlet a;\n</script><template>{{ b }}</template><script setup>c;</script>";
    let mut found = Vec::new();
    let facts = read_with(source, Dialect::Vue, |tree, start| {
        found.push((tree.body.len(), source.get(start..start + 2)));
    });
    assert_eq!(found, [(1, Some("\nl")), (1, Some("c;"))]);
    assert_eq!(facts.declarations.len(), 1);
}

/// Pieces of code, which the parser reads in every way it may.
const PIECES: &[&str] = &[
    "a",
    "b",
    "(a)",
    "(a, b)",
    "{}",
    "{ }",
    "{ a: b }",
    "[a]",
    "/",
    "/x/",
    "/[/]/",
    "/\"/",
    "/'/g",
    "/`/",
    "/(/",
    "/</",
    "/*c*/",
    "/*\n*/",
    "//c\n",
    "//\"\n",
    "<!--c",
    "-->c",
    "#!c",
    "'/'",
    "\"a\"",
    "`a`",
    "`${",
    "}`",
    "`${a}`",
    "5",
    "5.",
    "5.5",
    "0",
    "0.",
    "07.",
    "08.",
    "0x1",
    ".5",
    "1e5",
    "1e+5",
    "1n",
    "1_0",
    "if (a)",
    "if",
    "while (a)",
    "for (;;)",
    "for (a of b)",
    "for await (a of b)",
    "with (a)",
    "else",
    "do",
    "do a; while (b)",
    "try {} catch {}",
    "switch (a) {",
    "case a:",
    "default:",
    "class a {}",
    "class a {",
    "class a extends",
    "class",
    "function a() {}",
    "function () {}",
    "function a() {",
    "() => {}",
    "() =>",
    "a =>",
    "async",
    "await",
    "yield",
    "return",
    "throw",
    "typeof",
    "void",
    "delete",
    "new",
    "new.target",
    "import.meta",
    "import",
    "import a from 'b'",
    "export",
    "export default",
    "extends",
    "implements",
    "keyof",
    "infer",
    "readonly",
    "unique symbol",
    "as",
    "satisfies",
    "is",
    "asserts",
    "in",
    "of",
    "instanceof",
    "let",
    "const",
    "var",
    "let a",
    "let a:",
    "let a =",
    "type a =",
    "interface a {}",
    "interface a {",
    "namespace a",
    "module a {",
    "declare",
    "abstract",
    "enum a {}",
    "enum a {",
    "static",
    "get",
    "set",
    "private",
    "public",
    "override",
    "accessor",
    "global",
    "from",
    "using",
    "debugger",
    "break",
    "continue",
    "break a",
    "this",
    "super",
    "null",
    "true",
    "any",
    "string",
    "<",
    ">",
    "<<",
    ">>",
    ">>>",
    "<=",
    ">=",
    "<a>",
    "<a,>",
    "<T extends a>",
    "</a>",
    "<a/>",
    "<a b=\"c\">",
    "<a b={c}>",
    "<a b='/'>",
    "<>",
    "</>",
    "<a>'",
    "a<b>",
    "a<b>(c)",
    "?",
    "??",
    "?.",
    ":",
    "=",
    "==",
    "===",
    "=>",
    "!",
    "!=",
    "!==",
    "~",
    "+",
    "-",
    "*",
    "**",
    "%",
    "++",
    "--",
    "&&",
    "||",
    "&",
    "|",
    "^",
    "+=",
    "/=",
    "...",
    ".",
    ",",
    ";",
    "\n",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "@",
    "@a",
    "@a()",
    "#a",
    "#a in b",
    "\u{a0}",
    "\u{2028}",
    "a",
    "\\u{69}f",
    "if (a)",
    "\u{e9}",
    "$",
    "_",
    "\\",
    "a:",
    "a!",
    "a?",
    "a?.b",
    "a.if",
    "a.b",
    "\\u0061",
    "\\u{69}f",
    "\\u0069f (a)",
    "\\u{zz",
    "\\u{1111111111}",
    "\\x",
    "\\(",
    "<\\u0061,>",
    "typ\\u0065of",
    "\\u{61",
];

/// Whether the parser reads `tail` after `code`, where it may read only as far
/// as the scan lets it, and so finds out that the tail is too deep.
fn reached(code: &str, tail: &str, kind: SourceType) -> bool {
    let source = format!("{code}{}0b2", tail.repeat(60));
    let end = source.len().saturating_sub(3);
    let (jsx, types) = (kind.is_jsx(), kind.is_typescript());
    let Ok(safe) = nesting::safe(&source, jsx, types, 60 * 32 / 3) else {
        return false;
    };
    let arena = Allocator::default();
    let options = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&arena, &source[..safe], kind)
        .with_options(options)
        .parse();
    // The digit after `0b` is an error that only a parser that reads it finds.
    parsed.diagnostics.iter().any(|error| {
        let place = error.labels.first().map(|place| place.offset() as usize);
        place.is_some_and(|place| (end..end.saturating_add(3)).contains(&place))
    })
}

#[test]
fn a_deep_tail_after_any_code_is_weighed_or_not_read() {
    let mut seeded = lunarlight_testkit::Seeded::new(0x2545_f491_4f6c_dd1d);
    let mut next = |most: usize| seeded.below(most);
    for _ in 0..3_000 {
        let mut code = String::new();
        for _ in 0..=next(12) {
            code.push_str(PIECES[next(PIECES.len())]);
            code.push_str(["", " ", "\n"][next(3)]);
        }
        let tail = ["[", "(", "~"][next(3)];
        for dialect in [Dialect::TypeScript, Dialect::Tsx, Dialect::JavaScript] {
            assert!(!reached(&code, tail, dialect.kind()), "{code:?} {tail}");
        }
    }
}

#[test]
fn a_mark_at_the_start_moves_nothing() {
    for before in ["", "\u{feff}", "\u{feff}#!/usr/bin/env node\n", "#! node\n"] {
        let source = format!("{before}a('b');");
        let facts = read(&source, Dialect::JavaScript);
        assert_eq!(facts.errors, [], "{before:?}");
        assert_eq!(
            facts.calls.first().map(|call| call.at.start),
            Some(before.len())
        );
    }
}

/// The arguments of the first call of `source`.
fn given(source: &str) -> Vec<crate::Value> {
    let facts = read(source, Dialect::TypeScript);
    let call = facts.calls.into_iter().next().unwrap();
    call.arguments
        .into_iter()
        .map(|given| given.value)
        .collect()
}

#[test]
fn what_is_joined_and_what_may_be_there_is_given_in_its_order() {
    let source = "f('a.' + b + ('c' + d()) + `e${g}`, (h as string) + i!, j ? 'x' : (k || 'y'), l ?? 'z', m && 'w', n ? 'o' + p : 'q');";
    let shapes: Vec<_> = given(source)
        .iter()
        .map(|value| shape(source, value))
        .collect();
    assert_eq!(
        shapes,
        [
            "+['a.', b, 'c', d(), `e${g}`]",
            "+[h, i]",
            "?['x', k, 'y']",
            "?[l, 'z']",
            "m && 'w'",
            "?[+['o', p], 'q']",
        ]
    );
    let values = given(source);
    let and = values.get(4).unwrap();
    assert_eq!(and.kind, crate::Kind::Other);
}

#[test]
fn the_left_of_an_and_is_there_for_nothing_and_its_right_is_a_part() {
    let facts = read("f('y' && 'x');", Dialect::TypeScript);
    let strings: Vec<_> = (facts.strings.iter())
        .map(|one| (one.text.value(), one.position, one.partial))
        .collect();
    let argument = crate::Position::Argument { call: 0, index: 0 };
    assert_eq!(
        strings,
        [
            (Some("y"), crate::Position::Other, false),
            (Some("x"), argument, true)
        ]
    );
}

#[test]
fn an_error_is_followed_eight_parts_in_and_no_further() {
    // Each line opens what nothing closes and is indented one more, so each
    // part is one line in from the last, and the function is read only
    // where it is few enough lines in.
    let source = |lines: usize| {
        let mut source = String::new();
        for at in 0..lines {
            source.push_str(&" ".repeat(at));
            source.push_str("a(\n");
        }
        source.push_str(&" ".repeat(lines));
        source.push_str("function x() {}\n");
        source
    };
    let declared = |lines: usize| {
        let facts = read(&source(lines), Dialect::TypeScript);
        (facts.declarations.iter()).any(|one| one.name.as_deref() == Some("x"))
    };
    assert!(declared(8));
    assert!(!declared(9));
}

#[test]
fn a_long_row_of_joined_values_takes_no_stack() {
    for (repeated, kind) in [("f(a‹ + b›)", "joined"), ("f(a‹ ?? b›)", "choice")] {
        let source = many(repeated, OFTEN);
        let facts = on_a_small_stack(|| read(&source, Dialect::TypeScript));
        let value = &facts
            .calls
            .first()
            .unwrap()
            .arguments
            .first()
            .unwrap()
            .value;
        let parts = match &value.kind {
            crate::Kind::Joined(parts) => ("joined", parts.len()),
            crate::Kind::Choice(parts) => ("choice", parts.len()),
            _ => ("other", 0),
        };
        assert_eq!(parts, (kind, OFTEN + 1));
    }
}

#[test]
fn values_are_taken_apart_as_deep_as_the_deepest_and_no_deeper() {
    let mut nested = "'z'".to_owned();
    for _ in 0..crate::MOST_DEPTH {
        nested = format!("'a' + (x ? {nested} : 'b')");
    }
    let value = given(&format!("f({nested});")).into_iter().next().unwrap();
    let mut depth = 0;
    let mut inside = Some(&value);
    while let Some(value) = inside {
        inside = match &value.kind {
            crate::Kind::Joined(values) | crate::Kind::Choice(values) => {
                depth += 1;
                values
                    .iter()
                    .find(|value| value.at.end - value.at.start > 3)
            }
            _ => None,
        };
    }
    assert_eq!(depth, crate::MOST_DEPTH);
}

#[test]
fn a_name_with_half_of_a_surrogate_pair_keeps_its_digits() {
    let facts = read(
        r#"import a from "\ud800�"; import b from "x\udbffy"; enum E { "\udc00" = 1 }"#,
        Dialect::TypeScript,
    );
    let imported: Vec<_> = facts
        .imports
        .iter()
        .map(|one| one.from.as_deref())
        .collect();
    assert_eq!(
        imported,
        [Some("\u{fffd}d800\u{fffd}fffd"), Some("x\u{fffd}dbffy")]
    );
    let names: Vec<_> = facts
        .declarations
        .iter()
        .map(|one| one.name.as_deref())
        .collect();
    assert_eq!(names, [Some("E"), Some("\u{fffd}dc00")]);
}

#[test]
fn a_key_is_what_it_writes_and_a_method_is_a_function() {
    let source = r#"f({ "k": 1, 2: 3, [4]: 5, 1e21() {}, [6]() {} });"#;
    let object = given(source).into_iter().next().unwrap();
    let crate::Kind::Array(elements) = &object.kind else {
        panic!("an object is a list of its properties");
    };
    let keys: Vec<_> = elements
        .iter()
        .map(|element| shape(source, element.key.as_ref().unwrap()))
        .collect();
    assert_eq!(keys, ["\"k\"", "2", "4", "1e21", "6"]);
    let values: Vec<_> = elements.iter().map(|element| &element.value.kind).collect();
    assert_eq!(values.get(3), Some(&&crate::Kind::Function));
    let facts = read(source, Dialect::TypeScript);
    let methods: Vec<_> = facts
        .declarations
        .iter()
        .map(|one| one.name.as_deref())
        .collect();
    assert_eq!(methods, [Some("1000000000000000000000"), Some("6")]);
    let keyed = facts
        .strings
        .iter()
        .filter(|one| one.position == crate::Position::Key);
    assert_eq!(keyed.count(), 1);
}

#[test]
fn a_module_named_by_a_string_may_have_no_body() {
    let facts = read(
        r#"declare module "m"; declare module "n" { const a: 1; } namespace a.b {}"#,
        Dialect::Declarations,
    );
    let names: Vec<_> = facts
        .declarations
        .iter()
        .map(|one| one.name.as_deref())
        .collect();
    assert_eq!(
        names,
        [Some("m"), Some("n"), Some("a"), Some("a"), Some("b")]
    );
}
