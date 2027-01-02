use super::*;
use crate::testing::{Everything, Leaf, Names, Note, notes};
use crate::{Contract, Kind};

/// Why a contract of notes does not take `delivery`, and where.
fn refused(delivery: Delivery) -> (Kind, String) {
    let error = notes().sending(delivery).unwrap_err();
    (error.reason(), error.at().to_owned())
}

#[test]
fn a_webhook_says_its_name_its_type_and_when_it_is_sent() {
    let leaf = Delivery::of::<Leaf>("leaf.fell");
    assert_eq!((leaf.name(), leaf.body_type()), ("leaf.fell", "Leaf"));
    assert_eq!(leaf.what(), None);
    let said = leaf.clone().doc("In autumn.");
    assert_eq!(said.what(), Some("In autumn."));
    assert_eq!(Delivery::with("leaf.fell", &Described::of::<Leaf>()), leaf);
}

#[test]
fn a_contract_holds_each_webhook_and_the_types_it_carries() {
    let contract = Contract::new()
        .sending(Delivery::of::<Note>("note.kept"))
        .unwrap()
        .sending(Delivery::of::<Note>("note.lost"))
        .unwrap();
    let names: Vec<&str> = contract.deliveries().iter().map(Delivery::name).collect();
    assert_eq!(names, ["note.kept", "note.lost"]);
    let types: Vec<&str> = contract.types().map(|(name, _)| name).collect();
    assert_eq!(types, ["Note", "Owner"]);
    assert_eq!(contract.operations().len(), 0);
}

#[test]
fn a_webhook_a_contract_cannot_hold_is_refused() {
    let taken = notes().sending(Delivery::of::<Leaf>("leaf.fell")).unwrap();
    let twice = taken
        .sending(Delivery::of::<Note>("leaf.fell"))
        .unwrap_err();
    assert_eq!((twice.reason(), twice.at()), (Kind::Repeated, "leaf.fell"));
    for name in ["", " ", "..."] {
        assert_eq!(
            refused(Delivery::of::<Leaf>(name)),
            (Kind::Name, name.to_owned())
        );
    }
    assert_eq!(
        refused(Delivery::of::<Names>("names.told")),
        (Kind::Shape, "Names".to_owned())
    );
    let other = Described::new("Note", r#"{"type": "object"}"#);
    assert_eq!(
        refused(Delivery::with("note.kept", &other)),
        (Kind::Conflict, "Note".to_owned())
    );
    let misnamed = Described::new(
        "Mail",
        r#"{"type": "object", "properties": {"to": {"type": "string", "format": "emali"}}}"#,
    );
    assert_eq!(
        refused(Delivery::with("mail.sent", &misnamed)),
        (Kind::Format, "Mail".to_owned())
    );
    assert!(notes().sending(Delivery::of::<Everything>("all")).is_ok());
}
