use crate::php::read;
use crate::{Facts, Kind, Location, Parameter};

/// What each argument of each call of `facts` is: the parameter it is, as
/// its declaration and its place, or its text.
fn passed<'source>(
    source: &'source str,
    facts: &Facts,
) -> Vec<Vec<Result<(usize, usize), &'source str>>> {
    let text = |at: Location| at.text(source).unwrap();
    let call = |call: &crate::Call| {
        let argument = |argument: &crate::Argument| match argument.value.kind {
            Kind::Parameter { declaration, index } => Ok((declaration, index)),
            _ => Err(text(argument.value.at)),
        };
        call.arguments.iter().map(argument).collect()
    };
    facts.calls.iter().map(call).collect()
}

/// The names of the parameters of the declaration at `place`.
fn names(facts: &Facts, place: usize) -> Vec<Option<&str>> {
    let parameters = &facts.declarations[place].parameters;
    parameters
        .iter()
        .map(|parameter| parameter.name.as_deref())
        .collect()
}

#[test]
fn a_parameter_passed_on_says_which_one_it_is() {
    let source = "<?php class P { function loadModuleResources(string $namespace) { $this->loadTranslationsFrom($path, $namespace); } }";
    let facts = read(source);
    assert_eq!(names(&facts, 1), [Some("namespace")]);
    assert_eq!(passed(source, &facts), [vec![Err("$path"), Ok((1, 0))]]);
    let parameter = &facts.declarations[1].parameters[0];
    assert_eq!(parameter.at.text(source), Some("string $namespace"));
}

#[test]
fn a_parameter_says_how_it_is_passed_and_what_it_is_without_an_argument() {
    let source = "<?php function f(&$a, $b = 'x', int ...$c) {}";
    let facts = read(source);
    let said = |parameter: &'_ Parameter| -> (Option<String>, Option<&str>, bool, bool) {
        let default = parameter
            .default
            .as_ref()
            .map(|value| value.at.text(source).unwrap());
        (
            parameter.name.clone(),
            default,
            parameter.reference,
            parameter.variadic,
        )
    };
    let parameters: Vec<_> = facts.declarations[0].parameters.iter().map(said).collect();
    assert_eq!(
        parameters,
        [
            (Some("a".to_owned()), None, true, false),
            (Some("b".to_owned()), Some("'x'"), false, false),
            (Some("c".to_owned()), None, false, true),
        ]
    );
}

#[test]
fn a_closure_sees_what_it_uses_and_an_arrow_function_sees_everything() {
    let source = "<?php function f($a, $b) { $c = function ($d) use ($a) { g($a, $b, $d); }; $e = fn($x) => h($a, $x); }";
    let facts = read(source);
    assert_eq!(names(&facts, 1), [Some("d")]);
    assert_eq!(
        passed(source, &facts),
        [
            vec![Ok((0, 0)), Err("$b"), Ok((1, 0))],
            vec![Ok((0, 0)), Ok((2, 0))],
        ]
    );
    let bound = facts
        .bindings
        .iter()
        .map(|bound| bound.value.as_ref().map(|value| &value.kind));
    let bound: Vec<_> = bound.collect();
    assert_eq!(bound, [Some(&Kind::Function), Some(&Kind::Function)]);
}

#[test]
fn a_function_inside_a_function_sees_none_of_its_names() {
    let source = "<?php function f($a) { function g() { h($a); } $b = $a; } class C { public string $p { set(string $v) { h($v); } } }";
    let facts = read(source);
    assert_eq!(passed(source, &facts), [vec![Err("$a")], vec![Err("$v")]]);
    let bound = facts.bindings[0].value.as_ref().map(|value| &value.kind);
    assert_eq!(
        bound,
        Some(&Kind::Parameter {
            declaration: 0,
            index: 0
        })
    );
    assert_eq!(names(&facts, 3), Vec::<Option<&str>>::new());
}
