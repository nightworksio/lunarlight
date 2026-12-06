use crate::rust::read;
use crate::{Binding, Location, Step};

/// Each binding of `source`: its name, its path, and the text of its value.
fn bound(source: &str) -> Vec<(&str, Vec<Step>, Option<&str>)> {
    let facts = read(source);
    let text = |at: Location| at.text(source).unwrap();
    let said = |binding: &Binding| {
        assert_eq!(text(binding.at), binding.name);
        assert_eq!(binding.default, None);
        let value = binding.value.as_ref().map(|value| text(value.at));
        (text(binding.at), binding.path.clone(), value)
    };
    facts.bindings.iter().map(said).collect()
}

/// The step into the field `name`.
fn field(name: &str) -> Step {
    Step::Property(name.to_owned())
}

#[test]
fn a_let_binds_each_name_of_its_pattern() {
    let source = "fn f() { let t = i18n(); let (a, mut b): (u8, u8) = g(); let Some(c) = h() else { return }; let x; }";
    assert_eq!(
        bound(source),
        [
            ("t", vec![], Some("i18n()")),
            ("a", vec![Step::Index(0)], Some("g()")),
            ("b", vec![Step::Index(1)], Some("g()")),
            ("c", vec![Step::Index(0)], Some("h()")),
            ("x", vec![], None),
        ]
    );
}

#[test]
fn every_kind_of_pattern_gives_its_steps() {
    let source = "fn f() { let [first, .., (last, _)] = l; let [x, rest @ ..] = m; let A { b, c: &d, 0: (e), .. } = n; let g @ Some(h) = o; let 1 | 2 = p; }";
    assert_eq!(
        bound(source),
        [
            ("first", vec![Step::Index(0)], Some("l")),
            ("last", vec![Step::Back(1), Step::Index(0)], Some("l")),
            ("x", vec![Step::Index(0)], Some("m")),
            ("rest", vec![Step::Rest], Some("m")),
            ("b", vec![field("b")], Some("n")),
            ("d", vec![field("c")], Some("n")),
            ("e", vec![Step::Index(0)], Some("n")),
            ("g", vec![], Some("o")),
            ("h", vec![Step::Index(0)], Some("o")),
        ]
    );
}

#[test]
fn an_assignment_binds_what_it_assigns_to() {
    let source = "fn f() { a = g(); (b, .., c) = (1, 2, 3); [d, (e)] = h; S { i, j: k } = l; T(m) = n; o.p = 1; q += 1; _ = r; <S>::A = s; x::y = t; (u, 1.., ..2) = v; }";
    assert_eq!(
        bound(source),
        [
            ("a", vec![], Some("g()")),
            ("b", vec![], Some("1")),
            ("c", vec![Step::Back(1)], Some("(1, 2, 3)")),
            ("d", vec![Step::Index(0)], Some("h")),
            ("e", vec![Step::Index(1)], Some("h")),
            ("i", vec![field("i")], Some("l")),
            ("k", vec![field("j")], Some("l")),
            ("m", vec![Step::Index(0)], Some("n")),
            ("u", vec![Step::Index(0)], Some("v")),
        ]
    );
}

#[test]
fn the_variable_of_a_loop_is_bound_to_nothing() {
    let source = "fn f() { for (key, value) in map {} }";
    assert_eq!(
        bound(source),
        [
            ("key", vec![Step::Index(0)], None),
            ("value", vec![Step::Index(1)], None),
        ]
    );
}
