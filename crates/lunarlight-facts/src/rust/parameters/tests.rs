use crate::rust::read;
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

/// The names of the parameters of the declaration at `place`, and whether
/// each takes what is left.
fn names(facts: &Facts, place: usize) -> Vec<(Option<&str>, bool)> {
    let parameters = &facts.declarations[place].parameters;
    parameters
        .iter()
        .map(|parameter| (parameter.name.as_deref(), parameter.variadic))
        .collect()
}

#[test]
fn a_parameter_passed_on_says_which_one_it_is() {
    let source = "fn load(namespace: &str) { this.load_from(path, namespace); }";
    let facts = read(source);
    assert_eq!(names(&facts, 0), [(Some("namespace"), false)]);
    assert_eq!(passed(source, &facts), [vec![Err("path"), Ok((0, 0))]]);
    let parameter = &facts.declarations[0].parameters[0];
    assert_eq!(parameter.at.text(source), Some("namespace: &str"));
}

#[test]
fn a_method_takes_itself_first_and_a_pattern_binds_its_names() {
    let source = "impl A { fn m(&self, a: u8, (b, _): (u8, u8), mut d: u8) { f(self, a, b, d, A::a, <A>::a) } }";
    let facts = read(source);
    let expected = [
        (Some("self"), false),
        (Some("a"), false),
        (None, false),
        (Some("d"), false),
    ];
    assert_eq!(names(&facts, 1), expected);
    let arguments = [
        Ok((1, 0)),
        Ok((1, 1)),
        Err("b"),
        Ok((1, 3)),
        Err("A::a"),
        Err("<A>::a"),
    ];
    assert_eq!(passed(source, &facts), [arguments.to_vec()]);
    let bound = &facts.bindings[0];
    let value = bound
        .value
        .as_ref()
        .map(|value| (value.kind.clone(), value.at.text(source)));
    let parameter = Kind::Parameter {
        declaration: 1,
        index: 2,
    };
    assert_eq!(
        (bound.name.as_str(), bound.path.as_slice()),
        ("b", [Step::Index(0)].as_slice())
    );
    assert_eq!(value, Some((parameter, Some("(b, _)"))));
}

#[test]
fn a_name_declared_closer_is_no_parameter() {
    let source = "fn f(a: u8, b: u8, c: u8, d: u8, e: u8) {
        let a = g(a); g(a);
        if let Some(b) = x && let Some(d) = (y) { g(b, d) } else { g(b) } g(b);
        match x { c | Some(c) => g(c), _ => g(c) }
        while let Some(d) = y { g(d) }
        for e in z { g(e) } g(e);
        { let c = 1; } g(c);
        let [e, q @ ..] = r else { g(e) }; g(e, q);
    }";
    let facts = read(source);
    assert_eq!(
        passed(source, &facts),
        [
            vec![Ok((0, 0))],
            vec![Err("a")],
            vec![Err("b"), Err("d")],
            vec![Ok((0, 1))],
            vec![Ok((0, 1))],
            vec![Err("c")],
            vec![Ok((0, 2))],
            vec![Err("d")],
            vec![Err("e")],
            vec![Ok((0, 4))],
            vec![Ok((0, 2))],
            vec![Ok((0, 4))],
            vec![Err("e"), Err("q")],
        ]
    );
}

#[test]
fn a_closure_sees_the_names_around_it_and_an_item_none() {
    let source = "fn f(a: u8) -> String { let k = |b, c: u8| g(a, b, c); fn inner() { g(a) } format!(\"{a}{x}\") }";
    let facts = read(source);
    assert_eq!(names(&facts, 1), [(Some("b"), false), (Some("c"), false)]);
    assert_eq!(
        passed(source, &facts),
        [
            vec![Ok((0, 0)), Ok((1, 0)), Ok((1, 1))],
            vec![Err("a")],
            vec![Err("\"{a}{x}\"")]
        ]
    );
    let returned = facts.exits.last().and_then(|exit| exit.value.as_ref());
    let Some(Kind::Joined(parts)) = returned.map(|value| &value.kind) else {
        panic!("{returned:?}")
    };
    let kinds: Vec<_> = parts.iter().map(|part| part.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            Kind::Parameter {
                declaration: 0,
                index: 0
            },
            Kind::Name
        ]
    );
}

#[test]
fn a_foreign_function_may_take_what_is_left() {
    let source = "extern \"C\" { fn printf(format: *const u8, ...); fn g(a: u8, rest: ...); }";
    let facts = read(source);
    assert_eq!(names(&facts, 0), [(Some("format"), false), (None, true)]);
    assert_eq!(names(&facts, 1), [(Some("a"), false), (Some("rest"), true)]);
}

#[test]
fn every_name_of_a_pattern_hides_a_parameter_of_its_name() {
    let source = "fn f(m: u8, x: u8, z: u8, w: u8, u: u8, v: u8) { |(m, _): (u8, u8), A { x, y: (z) }, &w, v @ Some(u)| g(m, x, z, w, u, v); }";
    let facts = read(source);
    assert_eq!(names(&facts, 1), [(None, false); 4]);
    let arguments = ["m", "x", "z", "w", "u", "v"].map(Err);
    assert_eq!(passed(source, &facts), [arguments.to_vec()]);
    let bound: Vec<_> = facts
        .bindings
        .iter()
        .map(|bound| bound.name.as_str())
        .collect();
    assert_eq!(bound, ["m", "x", "z", "w", "v", "u"]);
}
