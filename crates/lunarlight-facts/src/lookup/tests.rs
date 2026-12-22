// The tests read PHP and JavaScript.
#![cfg(all(feature = "php", feature = "script"))]

use super::*;
use crate::script::{self, Dialect};
use crate::{Kind, Location, php};

/// The text of each literal `found`, in its order.
fn texts<'l>(found: impl Iterator<Item = &'l Literal>) -> Vec<Option<&'l str>> {
    found.map(|literal| literal.text.value()).collect()
}

#[test]
fn a_value_that_is_a_call_is_found_as_that_call() {
    let source = "<?php\n$t = f('a' . g('b'), 'c');\n";
    let facts = php::read(source);
    let lookup = facts.lookup();
    let value = facts.bindings[0].value.as_ref().unwrap();
    let call = lookup.call(value).unwrap();
    assert_eq!(call.name.as_deref(), Some("f"));
    // A value inside a call is not the call.
    let text = &call.arguments[1].value;
    assert!(lookup.call(text).is_none());
    let Kind::Joined(joined) = &call.arguments[0].value.kind else {
        panic!("{:?}", call.arguments[0].value);
    };
    assert_eq!(lookup.call(&joined[1]).unwrap().name.as_deref(), Some("g"));
}

#[test]
fn of_two_calls_at_the_same_bytes_the_first_is_found() {
    let mut facts = php::read("<?php\nf();\n");
    let mut inner = facts.calls[0].clone();
    inner.name = Some("g".to_owned());
    facts.calls.push(inner);
    let value = Value {
        at: facts.calls[0].at,
        kind: Kind::Call,
    };
    let lookup = facts.lookup();
    assert_eq!(lookup.call(&value).unwrap().name.as_deref(), Some("f"));
}

#[test]
fn the_literals_of_a_value_are_those_that_start_inside_it() {
    let source = "<?php\nf('a' . g('b' . $c) . 'd', 'e');\nh('f');\n";
    let facts = php::read(source);
    let lookup = facts.lookup();
    let call = &facts.calls[0];
    let first = &call.arguments[0].value;
    assert_eq!(
        texts(lookup.literals(first)),
        [Some("a"), Some("b"), Some("d")]
    );
    let second = &call.arguments[1].value;
    assert_eq!(texts(lookup.literals(second)), [Some("e")]);
    // A literal that starts where a value ends is not in it.
    let up_to = Value {
        at: Location {
            end: second.at.start,
            ..first.at
        },
        kind: Kind::Other,
    };
    assert_eq!(
        texts(lookup.literals(&up_to)),
        [Some("a"), Some("b"), Some("d")]
    );
}

#[test]
fn the_declarations_around_a_fact_run_from_the_innermost_out() {
    let source =
        "<?php\nclass A {\n  function m() {\n    $f = function () { g(); };\n  }\n}\nh();\n";
    let facts = php::read(source);
    let g = &facts.calls[0];
    let around = facts.around(g.within);
    let around: Vec<_> = around
        .map(|(at, declaration)| (at, declaration.kind))
        .collect();
    assert_eq!(
        around,
        [
            (2, DeclarationKind::Function),
            (1, DeclarationKind::Method),
            (0, DeclarationKind::Class),
        ]
    );
    // A fact of the file is in none.
    assert_eq!(facts.around(facts.calls[1].within).count(), 0);
    assert_eq!(facts.around(Some(facts.declarations.len())).count(), 0);
}

#[test]
fn declarations_that_lead_back_to_themselves_are_each_named_once_at_most() {
    let mut facts = php::read("<?php\nfunction a() {}\nfunction b() {}\n");
    facts.declarations[0].within = Some(1);
    facts.declarations[1].within = Some(0);
    let around: Vec<_> = facts.around(Some(0)).map(|(at, _)| at).collect();
    assert_eq!(around, [0, 1]);
}

/// The text of the value of the binding of `name` that holds for each call
/// of `name` in `source`, read as JavaScript.
fn bound(source: &str, name: &str) -> Vec<Option<String>> {
    let facts = script::read(source, Dialect::JavaScript);
    let lookup = facts.lookup();
    let calls = facts.calls.iter();
    let calls = calls.filter(|call| call.name.as_deref() == Some(name));
    let value = |binding: &Binding| binding.value.as_ref()?.at.text(source).map(str::to_owned);
    calls
        .map(|call| lookup.binding(name, call).and_then(value))
        .collect()
}

#[test]
fn a_name_is_bound_by_the_last_binding_before_the_call_in_the_innermost_function_with_one() {
    let source = "t('z');\nt = a();\nt('a');\nfunction f() {\n  t('b');\n  let t = other();\n  \
                  t('c');\n  const g = () => t('d');\n}\nt = b();\nt('e');\n";
    let a = Some("a()".to_owned());
    let other = Some("other()".to_owned());
    let b = Some("b()".to_owned());
    assert_eq!(
        bound(source, "t"),
        [None, a.clone(), a, other.clone(), other, b]
    );
    // A name the source gives nothing binds no call of it.
    assert_eq!(bound("t('a');\nu = b();\n", "t"), [None]);
}

#[test]
fn a_binding_in_a_variable_of_the_module_is_the_module_s() {
    let source = "const { t } = useI18n();\nfunction f() {\n  t('a');\n}\nconst u = t('b');\n";
    let given = Some("useI18n()".to_owned());
    assert_eq!(bound(source, "t"), [given.clone(), given]);
    // A binding in a function is that function's alone.
    let source = "function f() {\n  const t = a();\n}\nt('a');\n";
    assert_eq!(bound(source, "t"), [None]);
}

#[test]
fn a_binding_at_the_first_byte_of_the_source_is_found() {
    assert_eq!(bound("t = a();\nt('a');\n", "t"), [Some("a()".to_owned())]);
}
