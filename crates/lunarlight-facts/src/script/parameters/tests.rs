use crate::script::{Dialect, read};
use crate::{Facts, Kind, Location, Step};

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

/// The facts of `source`, which is TypeScript.
fn facts(source: &str) -> Facts {
    read(source, Dialect::TypeScript)
}

#[test]
fn every_kind_of_parameter_is_kept_and_named_where_it_is_one_name() {
    let source = "function f(a, b = a, { c }, [d]: string[], ...rest) { g(a, b, c, d, rest) }";
    let facts = facts(source);
    let said = |parameter: &crate::Parameter| {
        let default = parameter.default.as_ref().map(|value| value.kind.clone());
        (
            parameter.name.clone(),
            default,
            parameter.variadic,
            parameter.reference,
        )
    };
    let parameters: Vec<_> = facts.declarations[0].parameters.iter().map(said).collect();
    let parameter = |index| Kind::Parameter {
        declaration: 0,
        index,
    };
    assert_eq!(
        parameters,
        [
            (Some("a".to_owned()), None, false, false),
            (Some("b".to_owned()), Some(parameter(0)), false, false),
            (None, None, false, false),
            (None, None, false, false),
            (Some("rest".to_owned()), None, true, false),
        ]
    );
    let at = |index: usize| facts.declarations[0].parameters[index].at.text(source);
    assert_eq!((at(3), at(4)), (Some("[d]: string[]"), Some("...rest")));
    assert_eq!(
        passed(source, &facts),
        [vec![Ok((0, 0)), Ok((0, 1)), Err("c"), Err("d"), Ok((0, 4))]]
    );
    let bound: Vec<_> = facts
        .bindings
        .iter()
        .map(|bound| {
            let value = bound
                .value
                .as_ref()
                .map(|value| (value.kind.clone(), value.at.text(source)));
            (bound.name.as_str(), bound.path.clone(), value)
        })
        .collect();
    assert_eq!(
        bound,
        [
            (
                "c",
                vec![Step::Property("c".to_owned())],
                Some((parameter(2), Some("{ c }")))
            ),
            ("d", vec![Step::Index(0)], Some((parameter(3), Some("[d]")))),
        ]
    );
}

#[test]
fn a_name_declared_closer_is_no_parameter() {
    let source = "function f(a, b, c, d, e, i) {
        { let a; class b {} function c() {} g(a, b, c) }
        for (let d of x) g(d);
        for (const e in x) g(e);
        for (let i = 0;;) g(i);
        for (i = 0;;) g(i);
        try {} catch (a) { g(a) } try {} catch { g(a) }
        switch (x) { case 1: let b; g(b) }
        g(a, b, c, d, e);
    }";
    let facts = facts(source);
    assert_eq!(
        passed(source, &facts),
        [
            vec![Err("a"), Err("b"), Err("c")],
            vec![Err("d")],
            vec![Err("e")],
            vec![Err("i")],
            vec![Ok((0, 5))],
            vec![Err("a")],
            vec![Ok((0, 0))],
            vec![Err("b")],
            vec![Ok((0, 0)), Ok((0, 1)), Ok((0, 2)), Ok((0, 3)), Ok((0, 4))],
        ]
    );
}

#[test]
fn a_var_is_the_parameter_of_its_name_and_hides_one_around_it() {
    let source =
        "function f(a, b) { var a; g(a); function h() { { var b; } g(a, b) } for (b in o) g(b) }";
    let facts = facts(source);
    assert_eq!(
        passed(source, &facts),
        [
            vec![Ok((0, 0))],
            vec![Ok((0, 0)), Err("b")],
            vec![Ok((0, 1))]
        ]
    );
}

#[test]
fn a_method_an_arrow_function_and_an_object_take_parameters_too() {
    let source = "class A { m(a) { return (b) => [a, b] } }\nconst o = { n(c) { g(c) }, get p() { return 1 } }";
    let facts = facts(source);
    let named: Vec<_> = facts
        .declarations
        .iter()
        .map(|declared| (declared.name.as_deref(), declared.parameters.len()))
        .collect();
    assert_eq!(
        named,
        [
            (Some("A"), 0),
            (Some("m"), 1),
            (None, 1),
            (Some("o"), 0),
            (Some("n"), 1),
            (Some("p"), 0)
        ]
    );
    let returned = facts.exits[1]
        .value
        .as_ref()
        .map(|value| value.kind.clone());
    let Some(Kind::Array(elements)) = returned else {
        panic!("{returned:?}")
    };
    let kinds: Vec<_> = elements
        .iter()
        .map(|element| element.value.kind.clone())
        .collect();
    assert_eq!(
        kinds,
        [
            Kind::Parameter {
                declaration: 1,
                index: 0
            },
            Kind::Parameter {
                declaration: 2,
                index: 0
            },
        ]
    );
    assert_eq!(passed(source, &facts), [vec![Ok((4, 0))]]);
}
