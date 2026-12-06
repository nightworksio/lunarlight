//! The names a source gives values, and the part of each value a name gets.

use crate::{Binding, Element, Facts, Kind, Location, Step, Value};

/// A name that is given a value, before it is kept.
pub(crate) struct Bound {
    /// The name, without the `$` of PHP.
    pub(crate) name: String,
    /// Where the name is.
    pub(crate) at: Location,
    /// What it is given where the value has nothing at its path.
    pub(crate) default: Option<Value>,
    /// The declaration it is in.
    pub(crate) within: Option<usize>,
}

impl Facts {
    /// Keeps `bound`, which is given what is at `path` in `value`.
    ///
    /// Where the source writes that part of the value out, the binding has
    /// the part, and the steps that are left: `[$a, $b] = [1, 2]` gives `$b`
    /// the `2`. A caller that follows a name finds what it stands for at
    /// once, and a long list that gives many names is not kept again for
    /// every one of them.
    pub(crate) fn bind(&mut self, bound: Bound, path: &[Step], value: Option<&Value>) {
        let (value, path) = match value {
            Some(value) => {
                let (part, left) = reach(value, path);
                (Some(part.clone()), left)
            }
            None => (None, path),
        };
        self.bindings.push(Binding {
            name: bound.name,
            path: path.to_vec(),
            value,
            default: bound.default,
            at: bound.at,
            within: bound.within,
        });
    }
}

/// The part of `value` the source writes out at the start of `path`, and the
/// steps that are left after it.
fn reach<'value, 'path>(
    mut value: &'value Value,
    mut path: &'path [Step],
) -> (&'value Value, &'path [Step]) {
    while let Some((step, rest)) = path.split_first() {
        let Kind::Array(elements) = &value.kind else {
            break;
        };
        let Some(part) = element(elements, step) else {
            break;
        };
        value = part;
        path = rest;
    }
    (value, path)
}

/// The value of the element `step` names, where the elements say for certain
/// which one that is. An element that is spread in, or whose key is worked
/// out when the code runs, may stand in its place, and then none is.
fn element<'value>(elements: &'value [Element], step: &Step) -> Option<&'value Value> {
    match step {
        Step::Index(index) => {
            let before = elements.get(..=*index)?;
            let plain = before.iter().all(|one| one.key.is_none() && !one.spread);
            plain.then_some(&before.last()?.value)
        }
        Step::Property(name) => {
            let found = elements.iter().rposition(|one| key(one) == Some(name))?;
            let after = elements.get(found.saturating_add(1)..)?;
            let certain = after.iter().all(|one| key(one).is_some());
            certain.then_some(&elements.get(found)?.value)
        }
        Step::Back(_) | Step::Rest | Step::Computed => None,
    }
}

/// The key of `element`, where the source writes it out.
fn key(element: &Element) -> Option<&str> {
    let key = element.key.as_ref()?;
    let Kind::Text(text) = &key.kind else {
        return None;
    };
    text.value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lines, Piece, Quote, Text};

    /// A value of `kind`.
    fn value(kind: Kind) -> Value {
        Value {
            at: Lines::new("").locate(0..0),
            kind,
        }
    }

    /// An element of `key` and `kind`.
    fn element(key: Option<Kind>, kind: Kind, spread: bool) -> Element {
        Element {
            at: Lines::new("").locate(0..0),
            key: key.map(value),
            value: value(kind),
            spread,
        }
    }

    /// The text `said`.
    fn text(said: &str) -> Kind {
        Kind::Text(Text {
            quote: Quote::Single,
            pieces: vec![Piece::Text(said.to_owned())],
        })
    }

    /// What `elements` give at `path`, and the steps left.
    fn reached(elements: Vec<Element>, path: &[Step]) -> (Kind, usize) {
        let whole = value(Kind::Array(elements));
        let (part, left) = reach(&whole, path);
        (part.kind.clone(), left.len())
    }

    #[test]
    fn an_index_is_reached_where_no_key_or_spread_comes_before_it() {
        let plain = || {
            vec![
                element(None, Kind::Number, false),
                element(None, Kind::Null, false),
            ]
        };
        assert_eq!(reached(plain(), &[Step::Index(1)]), (Kind::Null, 0));
        assert!(matches!(
            reached(plain(), &[Step::Index(2)]),
            (Kind::Array(_), 1)
        ));
        let spread = vec![
            element(None, Kind::Name, true),
            element(None, Kind::Null, false),
        ];
        assert!(matches!(
            reached(spread, &[Step::Index(1)]),
            (Kind::Array(_), 1)
        ));
        let keyed = vec![element(Some(text("a")), Kind::Null, false)];
        assert!(matches!(
            reached(keyed, &[Step::Index(0)]),
            (Kind::Array(_), 1)
        ));
    }

    #[test]
    fn a_property_is_the_last_of_its_key_where_nothing_after_it_may_be_it() {
        let a = |kind| element(Some(text("a")), kind, false);
        let found = reached(
            vec![a(Kind::Number), a(Kind::Null)],
            &[Step::Property("a".into())],
        );
        assert_eq!(found, (Kind::Null, 0));
        let b = element(Some(text("b")), Kind::Name, false);
        let found = reached(vec![a(Kind::Null), b], &[Step::Property("a".into())]);
        assert_eq!(found, (Kind::Null, 0));
        let spread = element(None, Kind::Name, true);
        let found = reached(vec![a(Kind::Null), spread], &[Step::Property("a".into())]);
        assert!(matches!(found, (Kind::Array(_), 1)));
        let worked_out = element(Some(Kind::Name), Kind::Name, false);
        let found = reached(
            vec![a(Kind::Null), worked_out],
            &[Step::Property("a".into())],
        );
        assert!(matches!(found, (Kind::Array(_), 1)));
        let missing = reached(vec![a(Kind::Null)], &[Step::Property("b".into())]);
        assert!(matches!(missing, (Kind::Array(_), 1)));
    }

    #[test]
    fn steps_go_in_as_far_as_the_source_writes_the_value_out() {
        let inner = Kind::Array(vec![element(None, Kind::Call, false)]);
        let outer = vec![element(None, inner, false)];
        let path = [Step::Index(0), Step::Index(0), Step::Property("t".into())];
        assert_eq!(reached(outer, &path), (Kind::Call, 1));
        for step in [Step::Back(1), Step::Rest, Step::Computed] {
            let list = vec![element(None, Kind::Null, false)];
            assert!(matches!(reached(list, &[step]), (Kind::Array(_), 1)));
        }
        let name = value(Kind::Name);
        let (part, left) = reach(&name, &[Step::Index(0)]);
        assert_eq!((part.kind.clone(), left.len()), (Kind::Name, 1));
    }

    #[test]
    fn a_binding_without_a_value_keeps_its_whole_path() {
        let mut facts = Facts::default();
        let bound = Bound {
            name: "a".to_owned(),
            at: Lines::new("a").locate(0..1),
            default: None,
            within: Some(3),
        };
        facts.bind(bound, &[Step::Rest], None);
        let binding = &facts.bindings[0];
        assert_eq!(
            (binding.path.as_slice(), binding.value.as_ref()),
            ([Step::Rest].as_slice(), None)
        );
        assert_eq!((binding.name.as_str(), binding.within), ("a", Some(3)));
    }
}
