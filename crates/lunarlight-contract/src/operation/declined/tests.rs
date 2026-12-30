use crate::contract::Contract;
use crate::error::Kind;
use crate::operation::{Held, Method, Operation, Success};
use crate::testing::{NewNote, Note, Owner};

/// What `operation` declines with, by its status.
fn declined(operation: &Operation) -> Vec<(u16, &str)> {
    let declined = operation.declined().iter();
    declined.map(|it| (it.status(), it.answer())).collect()
}

/// The kind `operation` is refused by, where it is.
fn refused(operation: Operation) -> Option<Kind> {
    let taken = Contract::new().with(operation);
    taken.err().map(|error| error.reason())
}

#[test]
fn an_operation_declines_in_the_order_of_its_statuses_the_last_said_of_each() {
    let save = Operation::put("save", "/notes/{id}");
    assert_eq!(save.declined(), []);
    let save = save
        .declines::<Note>(412)
        .declines::<Note>(409)
        .declines::<Owner>(410)
        .declines::<Owner>(412);
    assert_eq!(
        declined(&save),
        [(409, "Note"), (410, "Owner"), (412, "Owner")]
    );
    // It succeeds as it did.
    let successes: Vec<u16> = save.successes().iter().map(Success::status).collect();
    assert_eq!(successes, [204]);
    let contract = Contract::new().with(save).unwrap();
    let held: Vec<&str> = contract.types().map(|(name, _)| name).collect();
    assert!(
        held.contains(&"Note") && held.contains(&"Owner"),
        "{held:?}"
    );
}

#[test]
fn a_request_is_declined_on_the_status_of_an_error_of_its_own() {
    let save = || Operation::put("save", "/notes/{id}").answers::<Note>(200);
    for status in [100, 200, 302, 399, 500, 503] {
        let declining = save().declines::<Note>(status);
        assert_eq!(refused(declining), Some(Kind::Status), "{status}");
    }
    for status in [400, 409, 499] {
        assert_eq!(refused(save().declines::<Note>(status)), None, "{status}");
    }
    // One among several is found too.
    let later = save().declines::<Note>(409).declines::<Note>(500);
    assert_eq!(refused(later), Some(Kind::Status));
}

#[test]
fn a_stream_a_file_and_a_head_decline_with_no_answer() {
    let stream = Operation::get("follow", "/notes").streams::<Note>(200);
    let file = Operation::get("export", "/notes").answers_file(200, Held::Memory);
    for operation in [stream, file] {
        assert_eq!(refused(operation.clone()), None);
        assert_eq!(refused(operation.declines::<Note>(409)), Some(Kind::Status));
    }
    let head = Operation::new(Method::Head, "look", "/notes");
    assert_eq!(refused(head.clone()), None);
    assert_eq!(refused(head.declines::<Note>(409)), Some(Kind::Body));
}

#[test]
fn an_answer_of_a_type_that_is_no_object_is_refused() {
    let words = crate::Described::new("Words", r#"{"type": "string"}"#);
    let save = Operation::put("save", "/notes/{id}")
        .body::<NewNote>()
        .declines_with(409, &words);
    assert_eq!(refused(save), Some(Kind::Shape));
}
