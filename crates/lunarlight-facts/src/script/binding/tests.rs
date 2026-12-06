use crate::script::{Dialect, read};
use crate::{Binding, Kind, Location, Step};

/// What a binding of a source says, in the source's own words.
#[derive(Debug, PartialEq)]
struct Said<'source> {
    name: &'source str,
    path: Vec<Step>,
    value: Option<&'source str>,
    default: Option<&'source str>,
}

/// Each binding of `source`, which is TypeScript.
fn bound(source: &str) -> Vec<Said<'_>> {
    let facts = read(source, Dialect::TypeScript);
    let text = |at: Location| at.text(source).unwrap();
    let said = |binding: &Binding| {
        assert_eq!(text(binding.at), binding.name);
        Said {
            name: text(binding.at),
            path: binding.path.clone(),
            value: binding.value.as_ref().map(|value| text(value.at)),
            default: binding.default.as_ref().map(|value| text(value.at)),
        }
    };
    facts.bindings.iter().map(said).collect()
}

/// What `name` says, from `value` at `path`.
fn said<'source>(
    name: &'source str,
    path: &[Step],
    value: Option<&'source str>,
    default: Option<&'source str>,
) -> Said<'source> {
    Said {
        name,
        path: path.to_vec(),
        value,
        default,
    }
}

/// The step into the property `name`.
fn property(name: &str) -> Step {
    Step::Property(name.to_owned())
}

#[test]
fn a_destructured_name_is_bound_to_its_property_of_the_value() {
    let found =
        bound("const { t, te: exists } = useI18n()\nconst i = i18n.getFixedT('ns'), u: string = i");
    assert_eq!(
        found,
        [
            said("t", &[property("t")], Some("useI18n()"), None),
            said("exists", &[property("te")], Some("useI18n()"), None),
            said("i", &[], Some("i18n.getFixedT('ns')"), None),
            said("u", &[], Some("i"), None),
        ]
    );
    let facts = read("let { a } = f()", Dialect::JavaScript);
    assert_eq!(
        facts.bindings[0].value.as_ref().map(|value| &value.kind),
        Some(&Kind::Call)
    );
    assert_eq!(facts.bindings[0].within, Some(0));
}

#[test]
fn every_kind_of_pattern_gives_its_steps() {
    let source = "const [a, , { b = 1, [k]: c, 'd': [e] = [], ...f }, ...g] = h; let i; for (const j of k) {}";
    assert_eq!(
        bound(source),
        [
            said("a", &[Step::Index(0)], Some("h"), None),
            said("b", &[Step::Index(2), property("b")], Some("h"), Some("1")),
            said("c", &[Step::Index(2), Step::Computed], Some("h"), None),
            said(
                "e",
                &[Step::Index(2), property("d"), Step::Index(0)],
                Some("h"),
                None
            ),
            said("f", &[Step::Index(2), Step::Rest], Some("h"), None),
            said("g", &[Step::Rest], Some("h"), None),
            said("i", &[], None, None),
            said("j", &[], None, None),
        ]
    );
}

#[test]
fn an_assignment_binds_what_it_assigns_to() {
    let source = "a = f(); ({ b, c: d = 2, [e]: g, h: [i = 3, , j.k], ...l } = m); [n, { o } = p, ...q] = r; s.t = 1; u += 1; module.exports = v";
    assert_eq!(
        bound(source),
        [
            said("a", &[], Some("f()"), None),
            said("b", &[property("b")], Some("m"), None),
            said("d", &[property("c")], Some("m"), Some("2")),
            said("g", &[Step::Computed], Some("m"), None),
            said("i", &[property("h"), Step::Index(0)], Some("m"), Some("3")),
            said("l", &[Step::Rest], Some("m"), None),
            said("n", &[Step::Index(0)], Some("r"), None),
            said("o", &[Step::Index(1), property("o")], Some("r"), None),
            said("q", &[Step::Rest], Some("r"), None),
        ]
    );
    let shorthand = bound("({ a = 1 } = b)");
    assert_eq!(
        shorthand,
        [said("a", &[property("a")], Some("b"), Some("1"))]
    );
}

#[test]
fn a_part_the_source_writes_out_is_the_value() {
    let source = "const [a, { b }] = [f(), { b: g() }]";
    assert_eq!(
        bound(source),
        [
            said("a", &[], Some("f()"), None),
            said("b", &[], Some("g()"), None),
        ]
    );
}
