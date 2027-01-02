use lunarlight_http::Keyed;
use lunarlight_typed::{Described, Typed};

use super::*;
use crate::operation::Held;
use crate::testing::{NewNote, Note, Notes, Shape, notes};

/// The kind and place of the error `operation` is refused with by the
/// contract of notes.
fn refused(operation: Operation) -> (Kind, String) {
    let error = notes().with(operation).unwrap_err();
    (error.reason(), error.at().to_owned())
}

/// A type of the name and the schema it is given.
macro_rules! typed {
    ($ty:ident, $name:literal, $schema:literal) => {
        struct $ty;

        impl Typed for $ty {
            const NAME: &str = $name;
            const SCHEMA: &str = $schema;
        }
    };
}

typed!(
    Lowered,
    "note",
    r#"{"type": "object", "properties": {"at": {"type": "integer"}}}"#
);
typed!(
    Reserved,
    "List",
    r#"{"type": "object", "properties": {"at": {"type": "integer"}}}"#
);
typed!(
    Outside,
    "Outside",
    r#"{"type": "object", "properties": {"a": {"$ref": "other.json"}}}"#
);
typed!(
    Rooted,
    "Rooted",
    r##"{"type": "object", "properties": {"a": {"$ref": "#"}}}"##
);
typed!(
    Identified,
    "Identified",
    r#"{"$id": "https://example.com/a", "type": "object"}"#
);
typed!(Unjson, "Unjson", r#"{"type": "object""#);
typed!(
    Misspelled,
    "Misspelled",
    r#"{"type": "object", "properties": {"a": {"minimun": 0}}}"#
);
typed!(
    Unresolved,
    "Unresolved",
    r##"{"type": "object", "properties": {"a": {"$ref": "#/$defs/Nowhere"}}}"##
);
typed!(OtherNote, "Note", r#"{"type": "object"}"#);
typed!(Text, "Text", r#"{"type": "string"}"#);
typed!(
    Exemplified,
    "Exemplified",
    r##"{"type": "object", "default": {"$ref": "other.json"}, "examples": [{"$id": "x"}], "properties": {"a": {"type": "object", "default": {"$ref": "#"}}}}"##
);
typed!(
    Quoted,
    "Quoted",
    r#"{"type": "object", "properties": {"$ref": {"type": "string"}}}"#
);

#[test]
fn a_contract_holds_its_operations_and_their_types_in_the_order_of_their_names() {
    let contract = notes();
    let names: Vec<&str> = contract.operations().iter().map(Operation::name).collect();
    assert_eq!(names, ["show note", "write note", "forget note", "draw"]);
    let types: Vec<&str> = contract.types().map(|(name, _)| name).collect();
    assert_eq!(types, ["NewNote", "Note", "Owner", "Shape"]);
    assert!(
        contract
            .types()
            .any(|(name, schema)| name == "Note" && schema == Note::SCHEMA)
    );
    let model = contract.model().unwrap();
    let defined: Vec<&str> = model
        .definitions()
        .iter()
        .map(|definition| definition.name.as_str())
        .collect();
    assert_eq!(defined, ["NewNote", "Note", "Owner", "Shape"]);
    assert!(
        contract
            .operations()
            .iter()
            .all(|operation| operation.types.each().next().is_none())
    );
}

#[test]
fn a_contract_of_no_type_has_no_model() {
    let contract = Contract::new()
        .with(Operation::delete("forget note", "/notes/{id}"))
        .unwrap();
    assert!(contract.model().is_none());
    assert_eq!(contract.types().count(), 0);
    assert_eq!(Contract::new(), Contract::default());
    assert_ne!(
        Contract::new(),
        notes(),
        "two that say other things are two"
    );
}

#[test]
fn a_type_named_already_with_its_schema_is_taken_once() {
    let contract = notes()
        .with(
            Operation::patch("edit note", "/notes/{id}")
                .body::<NewNote>()
                .answers::<Note>(200),
        )
        .unwrap();
    assert_eq!(contract.types().count(), 4);
}

#[test]
fn a_name_of_no_word_or_of_the_typescript_constructor_is_refused() {
    assert_eq!(
        refused(Operation::get("--", "/a")),
        (Kind::Name, "--".to_owned())
    );
    assert_eq!(
        refused(Operation::get("Constructor", "/a")),
        (Kind::Name, "Constructor".to_owned())
    );
}

#[test]
fn a_name_that_cases_as_another_s_is_repeated() {
    assert_eq!(
        refused(Operation::get("ShowNote", "/other")),
        (Kind::Repeated, "ShowNote".to_owned())
    );
    // Snake case parts them, and camel case writes both `listV2`.
    let listed = notes()
        .with(Operation::get("list v2", "/v2"))
        .unwrap()
        .with(Operation::get("list v 2", "/v-2"));
    assert_eq!(
        listed
            .map(|_| ())
            .map_err(|error| (error.reason(), error.at().to_owned())),
        Err((Kind::Repeated, "list v 2".to_owned()))
    );
    // PHP reads a method's name in any case.
    let cased = notes()
        .with(Operation::get("getAbC", "/abc"))
        .unwrap()
        .with(Operation::get("getABc", "/a-bc"));
    assert_eq!(
        cased
            .map(|_| ())
            .map_err(|error| (error.reason(), error.at().to_owned())),
        Err((Kind::Repeated, "getABc".to_owned()))
    );
}

#[test]
fn a_template_that_is_none_is_refused() {
    assert_eq!(
        refused(Operation::get("list", "notes")),
        (Kind::Template, "notes".to_owned())
    );
    // `OpenAPI` writes no parameter that takes the rest of a path.
    assert_eq!(
        refused(Operation::get("read", "/files/{+path}")),
        (Kind::Template, "/files/{+path}".to_owned())
    );
}

#[test]
fn a_method_and_template_routed_already_are_repeated_whatever_its_parameters_are_named() {
    assert_eq!(
        refused(Operation::get("read note", "/notes/{note}")),
        (Kind::Repeated, "GET /notes/{note}".to_owned())
    );
    let other = notes().with(Operation::patch("edit note", "/notes/{id}"));
    assert!(other.is_ok());
}

#[test]
fn a_route_named_otherwise_by_another_method_is_refused() {
    assert_eq!(
        refused(Operation::patch("edit note", "/notes/{note}")),
        (Kind::Parameter, "/notes/{note}".to_owned())
    );
}

#[test]
fn a_body_or_an_answer_where_the_method_or_the_status_carries_none_is_refused() {
    for operation in [
        Operation::get("list", "/list").body::<NewNote>(),
        Operation::new(Method::Head, "list", "/list").body::<NewNote>(),
        Operation::new(Method::Trace, "list", "/list").body::<NewNote>(),
        Operation::new(Method::Head, "list", "/list").answers::<Note>(200),
        Operation::get("list", "/list").answers::<Note>(204),
        Operation::post("list", "/list").answers::<Note>(205),
        Operation::post("list", "/list")
            .answers::<Note>(200)
            .answers::<Note>(204),
    ] {
        assert_eq!(refused(operation), (Kind::Body, "list".to_owned()));
    }
    for operation in [
        Operation::new(Method::Head, "list", "/list"),
        Operation::delete("list", "/list").body::<NewNote>(),
        Operation::post("list", "/list").answers::<Note>(206),
        Operation::post("list", "/list")
            .answers::<Note>(200)
            .answers_nothing(204),
    ] {
        assert!(notes().with(operation).is_ok());
    }
}

#[test]
fn a_status_that_is_no_success_is_refused() {
    for status in [199, 300, 404] {
        assert_eq!(
            refused(Operation::get("list", "/list").answers_nothing(status)),
            (Kind::Status, "list".to_owned())
        );
        let among = Operation::get("list", "/list")
            .answers_nothing(200)
            .answers_nothing(status);
        assert_eq!(refused(among), (Kind::Status, "list".to_owned()));
    }
    for status in [200, 299] {
        assert!(
            notes()
                .with(Operation::get("list", "/list").answers_nothing(status))
                .is_ok()
        );
    }
}

#[test]
fn a_parameter_named_as_the_key_an_operation_is_asked_with_is_refused() {
    let list = || Operation::post("list", "/list").query("Idempotency-Key", false);
    for keyed in [Keyed::Required, Keyed::Optional] {
        assert_eq!(
            refused(list().keyed(keyed)),
            (Kind::Parameter, "Idempotency-Key".to_owned())
        );
    }
    assert!(notes().with(list()).is_ok());
}

#[test]
fn a_parameter_of_no_word_named_body_or_named_twice_is_refused() {
    assert_eq!(
        refused(Operation::get("list", "/list").query("--", false)),
        (Kind::Name, "--".to_owned())
    );
    assert_eq!(
        refused(Operation::get("list", "/list/{_}")),
        (Kind::Name, "_".to_owned())
    );
    assert_eq!(
        refused(Operation::get("list", "/list").query("Body", false)),
        (Kind::Parameter, "Body".to_owned())
    );
    assert_eq!(
        refused(Operation::get("list", "/list/{note_id}").query("noteId", false)),
        (Kind::Parameter, "noteId".to_owned())
    );
    assert_eq!(
        refused(
            Operation::get("list", "/list")
                .query("tag", false)
                .query("tag", true)
        ),
        (Kind::Parameter, "tag".to_owned())
    );
    assert_eq!(
        refused(Operation::get("list", "/list/{user_2fa}").query("user2fa", false)),
        (Kind::Parameter, "user2fa".to_owned())
    );
}

#[test]
fn a_type_named_as_no_language_writes_a_type_keeps_its_name() {
    let lowered = Operation::get("list", "/list").answers::<Lowered>(200);
    let reserved = Operation::get("list", "/list").answers::<Reserved>(200);
    for (operation, name) in [(lowered, "note"), (reserved, "List")] {
        let contract = notes().with(operation).unwrap();
        assert!(contract.types().any(|(held, _)| held == name), "{name}");
        assert_eq!(
            contract
                .operations()
                .last()
                .and_then(|operation| operation.successes()[0].answer()),
            Some(name)
        );
    }
}

#[test]
fn a_reference_to_anything_but_a_type_of_the_contract_is_refused() {
    for (operation, at) in [
        (
            Operation::get("list", "/list").answers::<Outside>(200),
            "Outside",
        ),
        (
            Operation::get("list", "/list").answers::<Rooted>(200),
            "Rooted",
        ),
        (
            Operation::get("list", "/list").answers::<Identified>(200),
            "Identified",
        ),
    ] {
        assert_eq!(refused(operation), (Kind::Reference, at.to_owned()));
    }
}

#[test]
fn a_property_named_as_a_keyword_is_no_reference() {
    let contract = notes().with(Operation::get("list", "/list").answers::<Quoted>(200));
    assert!(contract.is_ok());
}

#[test]
fn a_reference_held_as_data_is_none() {
    let contract = notes().with(Operation::get("list", "/list").answers::<Exemplified>(200));
    assert_eq!(contract.err(), None);
}

#[test]
fn a_schema_that_is_not_json_or_not_read_as_types_is_refused_by_the_type() {
    assert_eq!(
        refused(Operation::get("list", "/list").answers::<Unjson>(200)),
        (Kind::Schema, "Unjson".to_owned())
    );
    let error = notes()
        .with(Operation::get("list", "/list").answers::<Misspelled>(200))
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Schema, "Misspelled"));
    assert_eq!(
        error.schema_error().map(lunarlight_schema::Error::kind),
        Some("untaken")
    );
    let error = notes()
        .with(Operation::get("list", "/list").answers::<Unresolved>(200))
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Schema, "Unresolved"));
}

#[test]
fn a_name_given_two_schemas_conflicts_within_an_operation_or_with_the_contract() {
    assert_eq!(
        refused(Operation::get("list", "/list").answers::<OtherNote>(200)),
        (Kind::Conflict, "Note".to_owned())
    );
    let doubled = Operation::post("list", "/list")
        .body::<OtherNote>()
        .answers::<Note>(200);
    let error = Contract::new().with(doubled).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Conflict, "Note"));
}

#[test]
fn a_body_or_an_answer_that_is_no_object_is_refused() {
    assert_eq!(
        refused(Operation::get("list", "/list").answers::<Notes>(200)),
        (Kind::Shape, "Notes".to_owned())
    );
    assert_eq!(
        refused(Operation::post("list", "/list").body::<Text>()),
        (Kind::Shape, "Text".to_owned())
    );
    assert!(
        notes()
            .with(Operation::post("list", "/list").body::<Shape>())
            .is_ok()
    );
}

#[test]
fn a_place_is_named_by_the_type_it_is_within() {
    assert_eq!(named("/$defs/Note/properties/text"), "Note");
    assert_eq!(named("/$defs/Note"), "Note");
    assert_eq!(named(""), "");
    assert_eq!(named("/other"), "/other");
}

/// The contract of one operation that answers `Answer` of `schema`, beside a
/// type of each kind for it to name.
fn answering(schema: &str) -> Result<Contract, Error> {
    let answer = Described::new("Answer", schema)
        .using(&Described::of::<Note>())
        .using(&Described::of::<Shape>())
        .using(&Described::of::<Notes>())
        .using(&Described::new(
            "Either",
            r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Shape"}]}"##,
        ));
    Contract::new().with(Operation::get("show", "/shown").answers_with(200, &answer))
}

#[test]
fn an_answer_of_one_of_a_few_objects_is_taken() {
    for schema in [
        r##"{"$ref": "#/$defs/Note"}"##,
        r##"{"$ref": "#/$defs/Either", "description": "Either."}"##,
        r##"{"anyOf": [{"$ref": "#/$defs/Either"}, {"$ref": "#/$defs/Note"}]}"##,
    ] {
        let contract = answering(schema).unwrap();
        assert_eq!(
            contract.operations()[0].successes()[0].answer(),
            Some("Answer")
        );
    }
}

#[test]
fn an_answer_of_objects_each_of_one_member_of_its_own_is_taken() {
    for schema in [
        r#"{"oneOf": [
            {"type": "object", "properties": {"size": {"type": "integer"}}, "required": ["size"], "additionalProperties": false},
            {"type": "object", "properties": {"font-family": {"type": "string"}}, "required": ["font-family"], "additionalProperties": false}
        ]}"#,
        r##"{"anyOf": [
            {"$ref": "#/$defs/Either"},
            {"type": "object", "properties": {"line-height": {"type": "number"}}, "required": ["line-height"]}
        ]}"##,
    ] {
        let contract = answering(schema).unwrap();
        assert_eq!(
            contract.operations()[0].successes()[0].answer(),
            Some("Answer")
        );
    }
}

#[test]
fn an_answer_that_may_be_no_object_is_refused() {
    for schema in [
        r##"{"$ref": "#/$defs/Notes"}"##,
        r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Notes"}]}"##,
        r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"type": "null"}]}"##,
        r##"{"anyOf": [{"$ref": "#/$defs/Either"}, {"type": "string"}]}"##,
        r#"{"type": "string"}"#,
        r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"type": "object", "properties": {"at": {"type": "integer"}}}]}"##,
        // Two options of one member are not told apart.
        r#"{"oneOf": [
            {"type": "object", "properties": {"size": {"type": "integer"}}, "required": ["size"]},
            {"type": "object", "properties": {"size": {"type": "string"}}, "required": ["size"]}
        ]}"#,
        r#"{"oneOf": [
            {"type": "object", "properties": {"size": {"type": "integer"}}, "required": ["size"]},
            {"type": "object", "properties": {"at": {"type": "integer"}}}
        ]}"#,
    ] {
        let error = answering(schema).unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::Shape, "Answer"));
    }
}

#[test]
fn a_body_whose_schema_is_made_as_the_program_runs_is_read() {
    let body = Described::new(
        "Draft",
        r##"{"type": "object", "properties": {"by": {"$ref": "#/$defs/Author"}}, "$defs": {"Author": {"type": "object", "properties": {"id": {"type": "string"}}}}}"##,
    );
    let draft = Operation::post("draft", "/drafts").body_with(&body);
    let contract = Contract::new().with(draft).unwrap();
    let names: Vec<&str> = contract.types().map(|(name, _)| name).collect();
    assert_eq!(names, ["Author", "Draft"]);
    assert_eq!(contract.operations()[0].body_type(), Some("Draft"));
    let broken = Operation::post("draft", "/drafts").body_with(&Described::new("Draft", "{"));
    let error = Contract::new().with(broken).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Schema, "Draft"));
}

#[test]
fn a_refusal_of_no_error_s_status_no_word_or_a_code_described_otherwise_is_refused() {
    let forget = || Operation::delete("forget", "/forget/{id}");
    assert_eq!(
        refused(forget().refuses("SHIPPED", 399)),
        (Kind::Status, "forget".to_owned())
    );
    assert_eq!(
        refused(forget().refuses("SHIPPED", 600)),
        (Kind::Status, "forget".to_owned())
    );
    assert_eq!(
        refused(forget().refuses("__", 409)),
        (Kind::Name, "__".to_owned())
    );
    assert_eq!(
        refused(forget().refuses("NOT_FOUND", 404).refuses("not-found", 404)),
        (Kind::Conflict, "NOT_FOUND".to_owned())
    );
    let shipped = notes()
        .with(Operation::post("ship", "/ship").refuses("SHIPPED", 409))
        .unwrap();
    let again = shipped
        .clone()
        .with(forget().refuses("SHIPPED", 410))
        .unwrap_err();
    assert_eq!((again.reason(), again.at()), (Kind::Conflict, "SHIPPED"));
    let written = shipped
        .clone()
        .with(forget().refuses("shipped", 409))
        .unwrap_err();
    assert_eq!(
        (written.reason(), written.at()),
        (Kind::Conflict, "shipped")
    );
    let taken = shipped
        .with(
            forget()
                .refuses("SHIPPED", 409)
                .refuses("GONE", 400)
                .refuses("DOWN", 599),
        )
        .unwrap();
    assert_eq!(
        taken.operations().last().map(|it| it.refusals().len()),
        Some(3)
    );
}

#[test]
fn a_file_answered_with_a_status_or_to_a_method_of_no_body_is_refused() {
    let file = |method: Method, status: u16| {
        Operation::new(method, "export", "/export").answers_file(status, Held::Memory)
    };
    assert_eq!(
        refused(file(Method::Get, 204)),
        (Kind::Body, "export".to_owned())
    );
    assert_eq!(
        refused(file(Method::Head, 200)),
        (Kind::Body, "export".to_owned())
    );
    assert!(notes().with(file(Method::Get, 200)).is_ok());
}

#[test]
fn a_body_or_an_answer_is_a_list_of_objects_and_of_nothing_else() {
    let names = |contract: &Contract| -> Vec<String> {
        contract.types().map(|(name, _)| name.to_owned()).collect()
    };
    let list = Operation::get("list notes", "/all").answers_list::<Note>(200);
    let contract = Contract::new().with(list).unwrap();
    assert_eq!(names(&contract), ["Note", "Owner"]);
    assert!(contract.operations()[0].successes()[0].is_list());
    assert!(!contract.operations()[0].body_is_list());

    let replace = Operation::put("replace notes", "/all").body_list::<NewNote>();
    let contract = Contract::new().with(replace).unwrap();
    assert_eq!(names(&contract), ["NewNote"]);
    assert!(contract.operations()[0].body_is_list());
    assert!(!contract.operations()[0].successes()[0].is_list());

    // Each item is an object, or one of a few.
    let drawn = notes()
        .with(Operation::put("draw all", "/all").body_list::<Shape>())
        .unwrap();
    assert!(drawn.operations().last().unwrap().body_is_list());

    // A list of lists, or of texts, is one of no object.
    assert_eq!(
        refused(Operation::get("list", "/list").answers_list::<Notes>(200)),
        (Kind::Shape, "Notes".to_owned())
    );
    assert_eq!(
        refused(Operation::post("list", "/list").body_list::<Text>()),
        (Kind::Shape, "Text".to_owned())
    );
    // A list is a body, which `204` carries none of.
    assert_eq!(
        refused(Operation::get("list", "/list").answers_list::<Note>(204)),
        (Kind::Body, "list".to_owned())
    );
    assert_eq!(
        refused(Operation::get("list", "/list").body_list::<NewNote>()),
        (Kind::Body, "list".to_owned())
    );
}

#[test]
fn a_file_s_content_type_is_a_type_and_a_subtype_and_neither_json_nor_events() {
    let picture = |media: &str| {
        Operation::get("show picture", "/notes/{id}/picture").answers_file_of(
            200,
            Held::Memory,
            media,
        )
    };
    for media in [
        "image/png",
        "image/*",
        "text/plain",
        "application/vnd.notes",
        "application/jsonl",
        "application/x-www-form-urlencoded",
    ] {
        let contract = notes().with(picture(media)).unwrap();
        let success = &contract.operations().last().unwrap().successes()[0];
        assert_eq!(success.content_type(), Some(media));
    }
    for media in [
        "",
        "png",
        "image/",
        "/png",
        "image/png/large",
        "image/p ng",
        "image/png; q=1",
        "image/png\r\nx-other: 1",
        "application/json",
        "Application/JSON",
        "application/vnd.notes+json",
        "application/problem+json",
        "Application/HAL+JSON",
        "text/event-stream",
    ] {
        assert_eq!(
            refused(picture(media)),
            (Kind::Media, media.to_ascii_lowercase()),
            "{media}"
        );
    }
    // A file of any content type names none.
    assert!(
        notes()
            .with(
                Operation::get("show picture", "/notes/{id}/picture")
                    .answers_file(200, Held::Memory)
            )
            .is_ok()
    );
    // A file is a body, of a content type or of any.
    assert_eq!(
        refused(
            Operation::get("show picture", "/notes/{id}/picture").answers_file_of(
                204,
                Held::Memory,
                "image/png"
            )
        ),
        (Kind::Body, "show picture".to_owned())
    );
}

/// The contract of one operation whose body is `Formed`, an object of one
/// member of `schema`.
fn formed(schema: &str) -> Result<Contract, Error> {
    let object = format!(r#"{{"type": "object", "properties": {{"it": {schema}}}}}"#);
    let body = Described::new("Formed", &object);
    Contract::new().with(Operation::post("form", "/forms").body_with(&body))
}

/// The schema of a value of the type `kind` that names `format`.
fn of(kind: &str, format: &str) -> String {
    format!(r#"{{"type": "{kind}", "format": "{format}"}}"#)
}

#[test]
fn a_type_declared_names_every_format_the_contract_knows() {
    for format in lunarlight_schema::FORMATS {
        assert!(formed(&of("string", format)).is_ok(), "{format}");
    }
    for (format, _) in lunarlight_codegen::WIDTHS {
        assert!(formed(&of("integer", format)).is_ok(), "{format}");
    }
    for format in ["float", "double"] {
        assert!(formed(&of("number", format)).is_ok(), "{format}");
    }
}

#[test]
fn a_type_declared_that_names_another_format_is_refused_with_where_it_is() {
    let error = formed(&of("string", "phone")).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Format, "Formed"));
    assert_eq!(
        error.to_string(),
        "the format is not one the contract knows: `phone` at `/properties/it/format` of \
         `Formed`; a string's formats are `lunarlight_schema::FORMATS`, a whole number's \
         `lunarlight_codegen::WIDTHS`, and a number's `float` and `double`"
    );
    let unknown = error.format().unwrap();
    assert_eq!(
        (
            unknown.of(),
            unknown.pointer(),
            unknown.name(),
            unknown.meant()
        ),
        ("Formed", "/properties/it/format", "phone", None)
    );

    let error = formed(&of("string", "emali")).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Format, "Formed"));
    assert_eq!(
        error.to_string(),
        "the format is not one the contract knows: `emali` at `/properties/it/format` of \
         `Formed`; did you mean `email`?"
    );
    assert_eq!(
        error.format().and_then(crate::Unknown::meant),
        Some("email")
    );

    // A width said of a string, and a string's format of a number, are
    // names no one reads there.
    for (kind, format) in [
        ("string", "int32"),
        ("integer", "email"),
        ("number", "int32"),
    ] {
        let error = formed(&of(kind, format)).unwrap_err();
        assert_eq!(error.reason(), Kind::Format, "{kind} {format}");
        assert_eq!(error.format().and_then(crate::Unknown::meant), None);
    }
}

#[test]
fn a_format_no_one_knows_is_refused_in_an_answer_and_in_a_type_it_uses() {
    let phone = Described::new("Phone", &of("string", "phone"));
    let answer = Described::new(
        "Answer",
        r##"{"type": "object", "properties": {"at": {"$ref": "#/$defs/Phone"}}}"##,
    )
    .using(&phone);
    let error = Contract::new()
        .with(Operation::get("show", "/shown").answers_with(200, &answer))
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Format, "Phone"));
    assert_eq!(error.format().map(crate::Unknown::pointer), Some("/format"));
}

#[test]
fn a_schema_that_is_none_is_refused_as_one_before_its_formats_are_read() {
    let broken = Described::new("Broken", r#"{"type": "string", "format": "phone""#);
    let error = Contract::new()
        .with(Operation::post("form", "/forms").body_with(&broken))
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Schema, "Broken"));
    assert!(error.format().is_none());
}

#[test]
fn a_refusal_answered_first_is_named_beside_an_operation_s_own_or_refused() {
    let own = Operation::get("show note", "/notes/{id}").refuses("GONE", 410);
    let named = |operation: &Operation| -> Vec<(String, u16)> {
        let refusals = operation.refusals().iter();
        refusals
            .map(|refusal| (refusal.code().to_owned(), refusal.status()))
            .collect()
    };
    let first = own.clone().refusing("BANNED", 403).unwrap();
    assert_eq!(
        named(&first),
        [("BANNED".to_owned(), 403), ("GONE".to_owned(), 410)]
    );
    let again = own.clone().refusing("GONE", 410).unwrap();
    assert_eq!(named(&again), [("GONE".to_owned(), 410)]);
    let error = own.refusing("GONE", 403).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Conflict, "GONE"));
}

#[test]
fn a_refusal_answered_first_is_named_by_each_operation_of_a_route_picked() {
    let notes_only = |path: &PathTemplate| path.as_str().starts_with("/notes");
    let refused = notes().refusing_on("BANNED", 403, notes_only).unwrap();
    let banned: Vec<(&str, bool)> = refused
        .operations()
        .iter()
        .map(|operation| {
            let refusals = operation.refusals().iter();
            let named = refusals.map(|refusal| (refusal.code(), refusal.status()));
            (operation.name(), named.eq([("BANNED", 403)]))
        })
        .collect();
    assert_eq!(
        banned,
        [
            ("show note", true),
            ("write note", true),
            ("forget note", true),
            ("draw", false)
        ]
    );
    let none = notes().refusing_on("BANNED", 403, |_| false).unwrap();
    assert_eq!(none, notes());
    // A status that is no error's, and a code another operation writes
    // alike on another status, are refused as an operation's own are.
    let error = notes().refusing_on("BANNED", 200, notes_only).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Status, "show note"));
    let gone = Operation::get("list", "/list").refuses("gone", 410);
    let error = notes()
        .with(gone)
        .unwrap()
        .refusing_on("GONE", 404, notes_only)
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Conflict, "gone"));
    let taken = Operation::get("list", "/notes").refuses("BANNED", 451);
    let error = Contract::new()
        .with(taken)
        .unwrap()
        .refusing_on("BANNED", 403, notes_only)
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Conflict, "BANNED"));
}

#[test]
fn a_type_named_twice_beside_others_is_one_where_its_schema_is() {
    const SCHEMA: &str = r#"{"type": "object", "properties": {"a": {"type": "string"}}}"#;
    let named = |second: &'static str| {
        let types = [("Extra", SCHEMA), ("Extra", second)];
        notes().naming(types.into_iter(), Formats::Any)
    };
    let held = named(SCHEMA).unwrap();
    assert_eq!(held.types().filter(|(name, _)| *name == "Extra").count(), 1);
    let refused = named(r#"{"type": "object"}"#).unwrap_err();
    assert_eq!((refused.reason(), refused.at()), (Kind::Conflict, "Extra"));
}
