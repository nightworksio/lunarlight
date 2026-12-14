use super::*;
use crate::testing::{NewNote, Note, Owner};

/// A type named as `Note` is, of another schema.
struct OtherNote;

impl Typed for OtherNote {
    const NAME: &'static str = "Note";
    const SCHEMA: &'static str = r#"{"type": "object"}"#;
}

#[test]
fn a_type_is_added_with_the_types_it_uses_each_once() {
    let mut types = Types::default();
    types.add::<Note>();
    types.add::<Owner>();
    types.add::<NewNote>();
    let names: Vec<&str> = types.held.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Note", "Owner", "NewNote"]);
    assert_eq!(types.held[0].1, Note::SCHEMA);
    assert_eq!(types.doubled, Vec::<String>::new());
}

#[test]
fn a_name_added_with_another_schema_is_doubled_once() {
    let mut types = Types::default();
    types.add::<Note>();
    types.add::<OtherNote>();
    types.add::<OtherNote>();
    assert_eq!(types.doubled, ["Note"]);
    assert_eq!(types.held.len(), 2);
}

#[test]
fn a_type_that_uses_none_adds_itself_alone() {
    let mut types = Types::default();
    types.add::<OtherNote>();
    assert_eq!(
        types.held,
        [("Note".to_owned(), OtherNote::SCHEMA.to_owned())]
    );
}
