use super::*;
use crate::{Name, Whole};

/// A message with a public and a private argument, and one within it with
/// one of each.
fn sent() -> Said<'static> {
    let inner = Said::new("acme.inner")
        .public("kind", Name::of("plain"))
        .private("path", "/home/robert");
    Said::new("acme.outer")
        .public("most", Whole::from(3_u8))
        .private("name", "Robert")
        .public("because", inner)
}

#[test]
fn a_message_holds_its_arguments_in_the_order_they_were_given() {
    let said = sent();
    assert_eq!(said.id(), "acme.outer");
    let given: Vec<_> = said
        .arguments()
        .iter()
        .map(|given| (given.name(), given.marking()))
        .collect();
    assert_eq!(
        given,
        [
            ("most", Marking::Public),
            ("name", Marking::Private),
            ("because", Marking::Public),
        ]
    );
    assert_eq!(
        said.arguments()[1].argument(),
        &Argument::Text("Robert".into())
    );
}

#[test]
fn what_is_shown_holds_no_private_argument_however_deep() {
    let shown = sent().shown();
    let inner = Said::new("acme.inner")
        .public("kind", Name::of("plain"))
        .private("path", Argument::Withheld);
    let expected = Said::new("acme.outer")
        .public("most", Whole::from(3_u8))
        .private("name", Argument::Withheld)
        .public("because", inner);
    assert_eq!(shown, expected);
}

/// Withheld is what a private argument leaves as, however it is marked.
#[test]
fn an_argument_that_is_withheld_leaves_as_null() {
    let withheld = Said::new("acme.a").public("path", Argument::Withheld);
    assert_eq!(
        withheld.json(),
        r#"{"id":"acme.a","arguments":{"path":null}}"#
    );
}

#[test]
fn a_private_argument_is_in_no_debug() {
    assert_eq!(
        format!("{:?}", sent()),
        "Said { id: \"acme.outer\", arguments: [most: Whole(Whole(3)), name: [withheld], \
         because: Said(Said { id: \"acme.inner\", arguments: [kind: Name(Name(\"plain\")), \
         path: [withheld]] })] }"
    );
}

#[test]
fn what_is_held_is_what_was_borrowed() {
    let name = String::from("Robert");
    let borrowed = Said::new("acme.outer").private("name", name.as_str());
    let held = borrowed.clone().into_owned();
    assert_eq!(borrowed, held);
    drop(name);
    assert_eq!(held.arguments()[0].argument(), &Argument::from("Robert"));
}
