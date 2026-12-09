//! What the vectors cannot hold: sources that are generated, and the tree.

use super::*;

/// How often something is repeated to find a reader that calls itself once
/// for each.
const OFTEN: usize = 5_000;

/// The facts of `source`, read on a stack that is enough for the frames of a
/// debug build at the weight a source may have, and not for one frame each
/// time something is repeated [`OFTEN`].
fn deep(source: String) -> Facts {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || read(&source))
        .unwrap()
        .join()
        .unwrap()
}

/// `repeated` around or beside itself: what is between its braces, often.
fn many(repeated: &str, often: usize) -> String {
    let (before, rest) = repeated.split_once('‹').unwrap();
    let (middle, after) = rest.split_once('›').unwrap();
    format!("{before}{}{after}", middle.repeat(often))
}

#[test]
fn what_lies_side_by_side_may_go_on_for_ever() {
    for repeated in [
        "‹f();›",
        "‹fn f() {}›",
        "const A: B = [‹1, ›];",
        "const A: B = [‹-1, ›];",
        "const A: B = [‹a(b), ›];",
        "fn f() { ‹if a { b } else { c }› }",
        "fn f() { ‹a = b;› }",
        "fn f(‹a: &B<C>, ›) {}",
        "fn f() { match a { ‹b => &c, › } }",
        "fn f() { match a { ‹b => {} › } }",
        "‹/// Documented.\n›fn f() {}",
        "fn f() { ‹#[a] {} › }",
        "‹use a::b; ›",
        "fn f() { ‹vec![a, b]; › }",
        "trait T { ‹fn f(&self) -> A; › }",
    ] {
        let facts = deep(many(repeated, OFTEN));
        assert_eq!(facts.errors, [], "{repeated}");
    }
}

#[test]
fn what_nests_for_ever_is_an_error() {
    for repeated in [
        "fn f() { ‹(› }",
        "‹{›",
        "‹}›",
        "‹<›",
        "fn f() { ‹!›a }",
        "fn f() { ‹-›a }",
        "fn f() { ‹*›a }",
        "fn f() { ‹return ›a }",
        "fn f() { ‹a = ›b }",
        "fn f() { ‹|a| ›b }",
        "fn f() { ‹||›b }",
        "fn f() { a‹.b()› }",
        "fn f() { a‹?› }",
        "fn f() { a‹ + b› }",
        "fn f() { a‹ as u8› }",
        "fn f() { ‹if a {} else ›{} }",
        "fn f() { ‹a..›b }",
        "fn f() { ‹'a: ›loop {} }",
        "fn f() { match a { ‹&›b => c } }",
        "fn f(a: ‹&›B) {}",
        "fn f(a: ‹fn() -> ›B) {}",
        "type A = ‹B<›C;",
    ] {
        let facts = deep(many(repeated, OFTEN));
        assert!(!facts.errors.is_empty(), "{repeated}");
    }
}

#[test]
fn what_nests_as_code_does_is_read() {
    for (repeated, often) in [
        ("fn f() { a‹.b(c)› }", 100),
        ("fn f() { a‹ + b› }", 100),
        ("fn f() { let a = ‹a == b && ›c; }", 50),
        ("fn f() { ‹!›a }", 100),
        ("fn f() { ‹if a {} else ›{} }", 100),
    ] {
        let facts = deep(many(repeated, often));
        assert_eq!(facts.errors, [], "{repeated}");
    }
    let nested = format!("fn f() {{ {}'a'{} }}", "g(".repeat(40), ")".repeat(40));
    assert_eq!(deep(nested).calls.len(), 40);
}

#[test]
fn macros_in_macros_are_read_until_they_are_too_deep() {
    let nested = |often: usize| {
        let (open, close) = ("a!(".repeat(often), ")".repeat(often));
        deep(format!("fn f() {{ {open}\"b\"{close} }}"))
    };
    // Its string literals are found however deep they are.
    for (often, calls) in [(1, 1), (5, 5), (OFTEN, 9)] {
        let facts = nested(often);
        let found = (facts.calls.len(), facts.strings.len(), facts.errors.len());
        assert_eq!(found, (calls, 1, 0), "{often}");
    }
}

#[test]
fn a_mark_at_the_start_moves_nothing() {
    for before in ["\u{feff}", "\u{feff}#!/usr/bin/env run\n", "#! run\n"] {
        let facts = read(&format!("{before}#![a]\nfn f() {{}}"));
        let at = facts.attributes.first().unwrap().at;
        assert_eq!(at.start, before.len() + 3, "{before:?}");
        assert_eq!(facts.errors, []);
        assert_eq!(facts.declarations.len(), 1, "{before:?}");
    }
    assert_eq!(read("#! [a]").attributes.len(), 1);
    assert_eq!(read("#!/usr/bin/env run"), Facts::default());
}

#[test]
fn the_tree_is_the_one_of_syn() {
    let file = tree("\u{feff}use a;\nuse b;").unwrap();
    assert_eq!(file.items.len(), 2);
}

#[test]
fn a_source_without_a_tree_says_where_and_why() {
    let deep = format!("fn f() {{ {}a }}", "!".repeat(OFTEN));
    for (source, code, start) in [
        ("fn f() {\n  )", "unreadable-token", 11),
        ("fn f() {\n  let = }", "syntax", 15),
        (&deep, "nesting-too-deep", 166),
    ] {
        let error = tree(source).err().unwrap();
        assert_eq!((error.code, error.at.start), (code, start));
    }
}

/// What `source` weighs: the least it may weigh and still be read.
fn weight(source: &str) -> usize {
    let tokens: TokenStream = source.parse().unwrap();
    let read = |most: &usize| depth::too_deep(tokens.clone(), *most).is_none();
    (0..1_000).find(read).unwrap()
}

#[test]
fn a_step_down_weighs_what_it_takes_of_the_stack() {
    for (source, expected) in [
        ("", 0),
        ("a", 1),
        ("1", 1),
        ("a.b", 3),
        ("a + b", 3),
        // A bracket, what is in it, and what is around it.
        ("()", 1),
        ("(a)", 26),
        ("a(b)", 27),
        ("((a))", 51),
        ("(a) + b", 26),
        // An operator is a step only before its operand.
        ("!a", 17),
        ("!!a", 33),
        ("a - b", 3),
        ("a - -b", 19),
        ("a? - b", 4),
        ("a[0] - b", 27),
        ("{} - b", 3),
        ("a = b", 10),
        ("|a| b", 19),
        ("a | b", 3),
        ("'a: loop {}", 20),
        // A word that another expression follows.
        ("return a", 17),
        ("return -a", 33),
        ("else a", 2),
        // What is done weighs nothing.
        ("a + b; c", 3),
        ("a + b, c", 3),
        ("return a, return b, c", 17),
        ("return a => return b", 25),
        ("a - b => c", 11),
        ("-a {} b {} c", 18),
        ("-a {} else b {} c", 21),
        ("-a {} as b {} c", 21),
        ("-a {} #[b] c", 25),
        // Attributes are read in a loop, and each may hold an expression.
        ("#[a] #[b] #[c] d", 25),
        ("#![a] #![b] c", 25),
        // Angle brackets are brackets, where a comma ends nothing.
        ("A<B>", 26),
        ("A<B, C>", 26),
        ("A<B<C>>", 51),
        ("A<B> + c", 26),
        ("A<B>, A<B>", 26),
        ("a < b; a < b", 26),
        ("fn() -> A<B>", 44),
        ("A<fn() -> B, C<D>>", 50),
        ("a > b", 2),
        // The parameters of a closure end nothing either.
        ("|a, b| c", 20),
        ("|a, b| c, |d| e", 20),
        ("|a| b; c, d, e", 19),
        // What a macro is given is weighed when it is read.
        ("a!(b(c(d)))", 3),
        ("a! b { c(d) }", 4),
        ("a != b(c)", 37),
    ] {
        assert_eq!(weight(source), expected, "{source}");
    }
}

/// The arguments of the first call of `body`, written in a function.
fn given(body: &str) -> (String, Vec<crate::Value>) {
    let source = format!("fn main() {{ {body} }}");
    let facts = read(&source);
    let call = facts.calls.into_iter().next().unwrap();
    let values = call.arguments.into_iter().map(|given| given.value);
    (source, values.collect())
}

/// `value` written out: a joined value as `+[…]`, a choice as `?[…]`, and
/// anything else as its text.
fn shape(source: &str, value: &crate::Value) -> String {
    let inner = |values: &[crate::Value]| {
        let each: Vec<_> = values.iter().map(|value| shape(source, value)).collect();
        each.join(", ")
    };
    match &value.kind {
        crate::Kind::Joined(values) => format!("+[{}]", inner(values)),
        crate::Kind::Choice(values) => format!("?[{}]", inner(values)),
        _ => value.at.text(source).unwrap().to_owned(),
    }
}

/// The shapes of the arguments of the first call of `body`.
fn shapes(body: &str) -> Vec<String> {
    let (source, values) = given(body);
    values.iter().map(|value| shape(&source, value)).collect()
}

#[test]
fn what_is_joined_is_given_in_its_order() {
    let body =
        "f(\"a\" + &b + (\"c\" + d()), e.to_owned() + &concat!(\"g\", h, concat!(\"i\", 1)));";
    assert_eq!(
        shapes(body),
        [
            "+[\"a\", b, \"c\", d()]",
            "+[e.to_owned(), \"g\", h, \"i\", 1]",
        ]
    );
}

#[test]
fn what_may_be_there_is_a_choice() {
    let body = "f(match a { 1 => \"x\", 2 => { g(); \"y\" } 3 => { g(); } _ => if b { \"z\" } else if c { { \"w\" } } else { \"v\" + d } }, if e { \"p\" }, if h { g(); } else { \"q\" });";
    assert_eq!(
        shapes(body),
        [
            "?[\"x\", \"y\", \"z\", \"w\", +[\"v\", d]]",
            "if e { \"p\" }",
            "?[\"q\"]",
        ]
    );
    assert_eq!(
        shapes("f(if a { g(); } else { h(); });"),
        ["if a { g(); } else { h(); }"]
    );
    assert_eq!(
        shapes("f(if a { format!(\"x{}\", b) } else { \"c\" });"),
        ["?[+[x, b], \"c\"]"]
    );
    let (_, values) = given("f(if a { b } else {}, match a {});");
    let kinds: Vec<_> = values.into_iter().map(|value| value.kind).collect();
    assert_eq!(kinds.last(), Some(&crate::Kind::Other));
    assert_eq!(
        kinds
            .first()
            .map(|kind| matches!(kind, crate::Kind::Choice(_))),
        Some(true)
    );
}

#[test]
fn a_format_joins_its_text_and_what_it_puts_in() {
    let body = "f(format!(\"a {} b {name} {x:.*} {0} é{{c}}\", p, q, x = s), std::format!(r#\"{}\"\"#, t), format!(\"{0:>1$}\", u, 5));";
    assert_eq!(
        shapes(body),
        [
            "+[a , p,  b , name,  , s,  , p,  é{{c}}]",
            "+[t, \"]",
            "+[u]",
        ]
    );
    let (source, values) = given(body);
    let crate::Kind::Joined(parts) = &values.first().unwrap().kind else {
        panic!()
    };
    let texts: Vec<_> = (parts.iter())
        .filter_map(|part| match &part.kind {
            crate::Kind::Text(text) => Some((text.quote, text.value().unwrap())),
            _ => None,
        })
        .collect();
    let bare = crate::Quote::Bare;
    assert_eq!(
        texts,
        [
            (bare, "a "),
            (bare, " b "),
            (bare, " "),
            (bare, " "),
            (bare, " é{c}")
        ]
    );
    let name = parts.get(3).unwrap();
    assert_eq!(
        (name.at.text(&source), &name.kind),
        (Some("name"), &crate::Kind::Name)
    );
}

#[test]
fn a_format_goes_on_after_each_doubled_brace_and_each_value() {
    assert_eq!(shapes("f(format!(\"a{{b}}{}d\", c));"), ["+[a{{b}}, c, d]"]);
    // `.*` puts in the value after the precision.
    assert_eq!(shapes("f(format!(\"{:.*}|{}\", 2, x, y));"), ["+[x, |, y]"]);
}

#[test]
fn a_format_that_cannot_be_taken_apart_is_a_call() {
    for format in [
        "format!(\"a\\n{}\", b)",
        "format!(\"a}\", b)",
        "format!(\"a{\", b)",
        "format!(\"{} {}\", b)",
        "format!(\"{5}\", b)",
        "format!(\"{b:.*}\")",
        "format!(b)",
        "format!(1)",
        "format!()",
        "format!(\"{}\", a.b = 1)",
        "format!(\"{}\", a::b = 1)",
        "format!(\"{}\" b)",
        "vec![\"a\", b]",
    ] {
        let (_, values) = given(&format!("f({format});"));
        let kinds: Vec<_> = values.into_iter().map(|value| value.kind).collect();
        assert_eq!(kinds, [crate::Kind::Call], "{format}");
    }
}

#[test]
fn a_row_of_joined_values_is_one_value() {
    // A longer row is too deep for the parser, and an error.
    let often = 200;
    let facts = deep(many("fn f() { g(a‹ + b›); }", often));
    assert_eq!(facts.errors, []);
    let value = &facts
        .calls
        .first()
        .unwrap()
        .arguments
        .first()
        .unwrap()
        .value;
    let crate::Kind::Joined(parts) = &value.kind else {
        panic!()
    };
    assert_eq!(parts.len(), often + 1);
}

#[test]
fn values_are_taken_apart_as_deep_as_the_deepest_and_no_deeper() {
    let mut nested = "\"z\"".to_owned();
    for _ in 0..crate::MOST_DEPTH {
        nested = format!("\"a\" + match x {{ 1 => {nested}, _ => \"b\" }}");
    }
    let (_, values) = given(&format!("f({nested});"));
    let mut depth = 0;
    let mut inside = values.first();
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
