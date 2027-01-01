use super::*;
use crate::contract::length;
use crate::testing::{everything, notes};
use crate::{Carrier, Form, Held, Operation};

mod checked;
mod files;
mod guarded;
mod latest;
mod lists;
mod operations;
mod types;
mod webhooks;

/// A service of notes as a writer of `OpenAPI` 3.0 describes one.
const NOTES: &str = include_str!("../../tests/documents/notes-3.0.json");

/// A library of media as a writer of `OpenAPI` 3.1 describes one.
const LIBRARY: &str = include_str!("../../tests/documents/library-3.1.json");

/// What an operation that answers nothing says of its answers.
const GONE: &str = r#""responses": {"204": {"description": "Gone."}}"#;

/// A document of `version`, of `paths` and `components` as they are
/// written.
fn document(version: &str, paths: &str, components: &str) -> String {
    format!(
        r#"{{"openapi": "{version}", "info": {{"title": "Notes", "version": "1"}}, "paths": {paths}, "components": {components}}}"#
    )
}

/// A document of 3.1 of one operation, of `method` on `/notes`, of the
/// members `operation`, and of the components `components`.
fn one(method: &str, operation: &str, components: &str) -> String {
    let paths = format!(r#"{{"/notes": {{"{method}": {{{operation}}}}}}}"#);
    document("3.1.0", &paths, components)
}

/// The contract of the document [`one`] writes, and what it skips.
fn read(method: &str, operation: &str, components: &str) -> (Contract, Vec<Skipped>) {
    Contract::read_any(&one(method, operation, components)).unwrap()
}

/// What the contract refused of the one operation `skipped` leaves out:
/// its kind and its place.
fn refused(skipped: &[Skipped]) -> (Kind, &str) {
    let mut errors = skipped.iter().filter_map(Skipped::error);
    let error = errors.next().unwrap();
    assert!(errors.next().is_none());
    (error.reason(), error.at())
}

/// Each part of `skipped`, as its place and its reason's name.
fn places(skipped: &[Skipped]) -> Vec<(&str, &str)> {
    skipped
        .iter()
        .map(|part| (part.at(), part.kind()))
        .collect()
}

/// The names of the operations of `contract`.
fn named(contract: &Contract) -> Vec<&str> {
    contract.operations().iter().map(Operation::name).collect()
}

/// The names of the types of `contract`.
fn types(contract: &Contract) -> Vec<&str> {
    contract.types().map(|(name, _)| name).collect()
}

#[test]
fn a_document_of_3_0_is_read_with_what_it_says_beside_listed() {
    let (contract, skipped) = Contract::read_any(NOTES).unwrap();
    let operations: Vec<(&str, Method, &str)> = contract
        .operations()
        .iter()
        .map(|operation| (operation.name(), operation.method(), operation.template()))
        .collect();
    assert_eq!(
        operations,
        [
            ("listNotes", Method::Get, "/notes"),
            ("createNote", Method::Post, "/notes"),
            ("get notes by id", Method::Get, "/notes/{id}"),
            ("delete notes by id", Method::Delete, "/notes/{id}"),
            ("exportNote", Method::Get, "/notes/{id}/export"),
        ]
    );
    let [list, create, show, forget, export] = contract.operations() else {
        panic!("five operations");
    };
    let queries: Vec<(&str, bool, bool)> = list
        .queries()
        .iter()
        .map(|query| (query.name(), query.required(), query.repeated()))
        .collect();
    assert_eq!(queries, [("limit", false, false), ("tag", false, true)]);
    assert_eq!(list.successes()[0].answer(), Some("Page"));
    assert_eq!(create.body_type(), Some("NewNote"));
    assert_eq!(
        (
            create.successes()[0].status(),
            create.successes()[0].answer()
        ),
        (201, Some("Note"))
    );
    assert_eq!(show.successes()[0].answer(), Some("Note"));
    assert_eq!(export.successes()[0].form(), Form::File(Held::Memory));
    assert_eq!(contract.carrier(), Some(&Carrier::bearer()));
    let public: Vec<bool> = contract
        .operations()
        .iter()
        .map(Operation::is_public)
        .collect();
    assert_eq!(public, [false, false, false, true, false]);
    assert_eq!(forget.successes()[0].status(), 204);
    assert_eq!(
        places(&skipped),
        [
            ("/info/description", "unheld"),
            ("/info/license", "unheld"),
            ("/servers", "unheld"),
            ("/tags", "unheld"),
            ("/paths/~1notes/get/tags", "unheld"),
            ("/paths/~1notes/get/summary", "unheld"),
            ("/paths/~1notes/get/parameters/2", "parameter"),
            (
                "/paths/~1notes/get/responses/200/content/application~1xml",
                "media_type"
            ),
            ("/paths/~1notes/get/responses/default", "response"),
            ("/paths/~1notes/post/requestBody", "optional_body"),
            ("/paths/~1notes/post/responses/201/headers", "unheld"),
            ("/paths/~1notes/post/responses/422", "response"),
            (
                "/paths/~1notes~1{id}/parameters/0/schema",
                "parameter_schema"
            ),
            ("/paths/~1notes~1import/post", "operation"),
            ("/components/parameters/Limit/description", "unheld"),
            ("/components/parameters/Limit/schema", "parameter_schema"),
            ("/components/securitySchemes/token/bearerFormat", "unheld"),
            ("/components/schemas/NewNote/xml", "keyword"),
        ]
    );
    let refused = skipped.iter().find_map(Skipped::error).unwrap();
    assert_eq!(
        (refused.reason(), refused.at()),
        (
            Kind::Unread,
            "/paths/~1notes~1import/post/requestBody/content"
        )
    );
}

#[test]
fn the_schemas_of_a_document_of_3_0_are_translated() {
    let (contract, _) = Contract::read_any(NOTES).unwrap();
    let types: Vec<(&str, &str)> = contract.types().collect();
    assert_eq!(
        types,
        [
            (
                "NewNote",
                r#"{"type":"object","required":["text"],"properties":{"text":{"type":"string"}}}"#
            ),
            (
                "Note",
                concat!(
                    r#"{"type":"object","required":["id","text"],"properties":{"#,
                    r#""id":{"type":"string"},"#,
                    r#""text":{"type":"string","examples":["Buy milk"]},"#,
                    r#""pinned_by":{"type":["string","null"]},"#,
                    r#""weight":{"type":"number","exclusiveMinimum":0},"#,
                    r#""cover":{"type":"string","contentEncoding":"base64"}}}"#
                )
            ),
            (
                "Page",
                concat!(
                    r##"{"type":"object","required":["notes"],"properties":{"##,
                    r##""notes":{"type":"array","items":{"$ref":"#/$defs/Note"}},"##,
                    r##""next":{"type":["string","null"]}}}"##
                )
            ),
        ]
    );
}

#[test]
fn a_document_of_3_1_is_read_with_what_it_says_beside_listed() {
    let (contract, skipped) = Contract::read_any(LIBRARY).unwrap();
    assert_eq!(
        named(&contract),
        [
            "GetInfo",
            "get items",
            "post items",
            "get items by item id events"
        ]
    );
    let [info, items, find, follow] = contract.operations() else {
        panic!("four operations");
    };
    assert_eq!(info.successes()[0].answer(), Some("GetInfoAnswer"));
    let refused: Vec<(&str, u16)> = items
        .refusals()
        .iter()
        .map(|refusal| (refusal.code(), refusal.status()))
        .collect();
    assert_eq!(refused, [("NO_LIBRARY", 404)]);
    assert_eq!(items.queries()[0].name(), "ids");
    assert!(!items.queries()[0].repeated());
    assert_eq!(find.body_type(), Some("Query"));
    assert_eq!(
        (follow.successes()[0].answer(), follow.successes()[0].form()),
        (Some("Change"), Form::Events)
    );
    assert_eq!(
        contract.carrier(),
        Some(&Carrier::header("X-Library-Token"))
    );
    let public: Vec<bool> = contract
        .operations()
        .iter()
        .map(Operation::is_public)
        .collect();
    assert_eq!(public, [true, false, false, false]);
    let types: Vec<&str> = contract.types().map(|(name, _)| name).collect();
    assert_eq!(types, ["Change", "GetInfoAnswer", "Item", "Items", "Query"]);
    assert_eq!(
        places(&skipped),
        [
            ("/webhooks/scanned/post", "unheld"),
            ("/paths/~1Items/get/parameters/0/schema", "parameter_schema"),
            ("/paths/~1Items/post/security/1", "security"),
            ("/paths/~1Items~1{itemId}~1Images/get", "operation"),
            (
                "/components/requestBodies/Query/content/application~1json/example",
                "unheld"
            ),
            ("/components/securitySchemes/session", "security"),
            ("/components/schemas/Item/discriminator", "keyword"),
            ("/components/schemas/Image/$ref", "reference"),
            ("/components/schemas/Images", "reference"),
        ]
    );
    let refused = skipped.iter().find_map(Skipped::error).unwrap();
    assert_eq!(
        (refused.reason(), refused.at()),
        (Kind::Reference, "Images")
    );
}

#[test]
fn a_document_this_crate_writes_is_read_as_it_is_read_back_with_nothing_skipped() {
    let guarded = notes().guarded_by(Carrier::header("x-api-key")).unwrap();
    for contract in [notes(), everything(), guarded] {
        let openapi = contract.openapi("Notes", "1.0.0");
        let (read, skipped) = Contract::read_any(&openapi).unwrap();
        assert!(skipped.is_empty(), "{:?}", places(&skipped));
        assert_eq!(read, Contract::read(&openapi).unwrap());
        assert_eq!(read.openapi("Notes", "1.0.0"), openapi);
    }
}

#[test]
fn a_document_of_each_version_read_is_read() {
    for version in ["3.0.0", "3.0.4", "3.1.0", "3.1.2"] {
        let (contract, skipped) = Contract::read_any(&document(version, "{}", "{}")).unwrap();
        assert_eq!(contract, Contract::new(), "{version}");
        assert!(skipped.is_empty(), "{version}");
    }
}

#[test]
fn a_schema_is_translated_in_a_document_of_3_0_alone() {
    let components = r#"{"schemas": {"Note": {"type": "object", "properties": {"text": {"type": "string", "nullable": true}}}}}"#;
    let (old, skipped) = Contract::read_any(&document("3.0.3", "{}", components)).unwrap();
    let types: Vec<(&str, &str)> = old.types().collect();
    assert_eq!(
        types,
        [(
            "Note",
            r#"{"type":"object","properties":{"text":{"type":["string","null"]}}}"#
        )]
    );
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
    let (new, skipped) = Contract::read_any(&document("3.1.0", "{}", components)).unwrap();
    let types: Vec<(&str, &str)> = new.types().collect();
    assert_eq!(
        types,
        [(
            "Note",
            r#"{"type":"object","properties":{"text":{"type":"string"}}}"#
        )]
    );
    assert_eq!(
        places(&skipped),
        [(
            "/components/schemas/Note/properties/text/nullable",
            "keyword"
        )]
    );
}

#[test]
fn a_document_of_any_other_version_is_refused_by_its_version() {
    for version in ["2.0", "3.3.0", "4.0.0", "3.1", "3.0", "31.0.0", ""] {
        let error = Contract::read_any(&document(version, "{}", "{}")).unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::Version, "/openapi"));
    }
    for document in [
        r#"{"swagger": "2.0", "paths": {}}"#,
        r#"{"openapi": 3.1}"#,
        "[]",
        "3",
    ] {
        let error = Contract::read_any(document).unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::Version, "/openapi"));
    }
}

#[test]
fn a_document_that_is_not_json_with_each_key_once_is_unread() {
    for document in ["", "{", r#"{"openapi": "3.1.0", "openapi": "3.1.0"}"#] {
        let error = Contract::read_any(document).unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::Unread, ""));
    }
}

#[test]
fn a_document_nested_deeper_than_is_read_is_unread() {
    let deep = format!(
        r#"{{"openapi": "3.1.0", "x-deep": {}0{}}}"#,
        "[".repeat(200),
        "]".repeat(200)
    );
    let error = Contract::read_any(&deep).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
}

#[test]
fn what_stands_around_the_paths_is_listed() {
    let document = r#"{
        "openapi": "3.1.0",
        "info": {"title": "Notes", "version": "1", "summary": "Notes.", "contact": {}},
        "jsonSchemaDialect": "https://spec.openapis.org/oas/3.1/dialect/base",
        "externalDocs": {"url": "https://notes.example"},
        "x-audience": "public",
        "paths": {
            "x-paths": 1,
            "/notes": {"summary": "Notes.", "servers": [], "x-item": 1, "parameters": []}
        },
        "components": {"schemas": {}, "headers": {}, "examples": {}, "links": {}, "callbacks": {}, "pathItems": {}}
    }"#;
    let (contract, skipped) = Contract::read_any(document).unwrap();
    assert_eq!(contract, Contract::new());
    assert_eq!(
        places(&skipped),
        [
            ("/info/summary", "unheld"),
            ("/info/contact", "unheld"),
            ("/jsonSchemaDialect", "unheld"),
            ("/externalDocs", "unheld"),
            ("/x-audience", "unheld"),
            ("/paths/x-paths", "unheld"),
            ("/paths/~1notes/summary", "unheld"),
            ("/paths/~1notes/servers", "unheld"),
            ("/paths/~1notes/x-item", "unheld"),
            ("/components/headers", "unheld"),
            ("/components/examples", "unheld"),
            ("/components/links", "unheld"),
            ("/components/callbacks", "unheld"),
            ("/components/pathItems", "unheld"),
        ]
    );
}

#[test]
fn a_document_of_as_many_operations_as_are_read_is_read_and_of_one_more_is_too_large() {
    let paths = |count: usize| {
        let each: Vec<String> = (0..count)
            .map(|at| format!(r#""/p{at}": {{"get": {{{GONE}}}}}"#))
            .collect();
        format!("{{{}}}", each.join(","))
    };
    let (contract, skipped) =
        Contract::read_any(&document("3.1.0", &paths(Limits::OPERATIONS), "{}")).unwrap();
    assert_eq!(contract.operations().len(), Limits::OPERATIONS);
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
    let more = paths(Limits::OPERATIONS.saturating_add(1));
    let error = Contract::read_any(&document("3.1.0", &more, "{}")).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, "/paths"));
}

#[test]
fn a_document_of_as_many_parts_skipped_as_are_kept_is_read_and_of_one_more_is_too_large() {
    let extended = |count: usize| {
        let each: Vec<String> = (0..count).map(|at| format!(r#""x-{at}": 0"#)).collect();
        format!(r#"{{"openapi": "3.1.0", {}}}"#, each.join(","))
    };
    let (_, skipped) = Contract::read_any(&extended(Limits::SKIPPED)).unwrap();
    assert_eq!(skipped.len(), Limits::SKIPPED);
    let error = Contract::read_any(&extended(Limits::SKIPPED.saturating_add(1))).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));
}

#[test]
fn the_pointers_of_the_parts_skipped_are_kept_as_far_as_their_bound() {
    // Each pointer is 64 KiB: `/paths/~1`, the path's name and `/x-000`.
    let long = 64 * 1024;
    let name = "a".repeat(long - "/paths/~1/x-000".len());
    let extended = |count: usize| {
        let each: Vec<String> = (0..count).map(|at| format!(r#""x-{at:03}": 0"#)).collect();
        document(
            "3.1.0",
            &format!(r#"{{"/{name}": {{{}}}}}"#, each.join(",")),
            "{}",
        )
    };
    let room = Limits::POINTED / long;
    // 16 megabytes in all.
    assert_eq!(room, 256);
    let (_, skipped) = Contract::read_any(&extended(room)).unwrap();
    assert_eq!(skipped.len(), room);
    let error = Contract::read_any(&extended(room + 1)).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));
}

#[test]
fn an_item_that_many_operations_name_is_a_type_of_each_as_far_as_its_bound() {
    let long = "a".repeat(900_000);
    let components = format!(
        r#"{{"schemas": {{"Rows": {{"type": "array", "items": {{"type": "object", "description": "{long}"}}}}}}}}"#
    );
    let answer = r##""responses": {"200": {"description": "Rows.", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Rows"}}}}}"##;
    let each: Vec<String> = (0..=Limits::REACHED / long.len())
        .map(|at| format!(r#""/p{at}": {{"get": {{{answer}}}}}"#))
        .collect();
    let paths = format!("{{{}}}", each.join(","));
    let error = Contract::read_any(&document("3.1.0", &paths, &components)).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));
}

/// A document of as many types as `count`, each of as long a description as
/// `long`, and an operation that answers the first.
fn many_types(count: usize, long: usize) -> String {
    let says = "a".repeat(long);
    let each: Vec<String> = (0..count)
        .map(|at| {
            format!(
                r#""Type{at}": {{"type": "object", "description": "{says}", "properties": {{"text": {{"type": "string"}}}}}}"#
            )
        })
        .collect();
    let answer = r##"{"/first": {"get": {"operationId": "getFirst", "responses": {"200": {"description": "One.", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Type0"}}}}}}}}"##;
    let components = format!(r#"{{"schemas": {{{}}}}}"#, each.join(","));
    document("3.1.0", answer, &components)
}

#[test]
fn a_document_longer_than_a_megabyte_is_read_within_its_callers_limits() {
    let long = many_types(20, 80 * 1024);
    assert!(long.len() > Limits::BYTES);
    for refused in [
        Contract::read(&long),
        Contract::read_any(&long).map(|read| read.0),
    ] {
        let error = refused.unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));
    }
    let just = Limits::new().bytes(long.len());
    let (contract, skipped) = Contract::read_any_within(&long, just).unwrap();
    assert_eq!((contract.types().count(), skipped.len()), (20, 0));
    let less = Limits::new().bytes(long.len() - 1);
    for refused in [
        Contract::read_within(&long, less),
        Contract::read_any_within(&long, less).map(|read| read.0),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::TooLarge);
    }

    // What it writes is read back, and a type is added to it, within the
    // limits it keeps.
    let written = contract.openapi("Types", "1");
    let wide = Limits::new().bytes(written.len());
    assert_eq!(Contract::read_within(&written, wide).unwrap(), contract);
    let note = crate::Described::new(
        "Note",
        r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#,
    );
    let sent = contract
        .sending(crate::Delivery::with("noted", &note))
        .unwrap();
    assert_eq!(sent.types().count(), 21);
}

#[test]
fn each_bound_of_a_document_is_its_callers() {
    let gone = format!(r#"{{"/a": {{"get": {{{GONE}}}}}, "/b": {{"get": {{{GONE}}}}}}}"#);
    let operations = document("3.1.0", &gone, "{}");
    let hooks = r#"{"openapi": "3.1.0", "webhooks": {"a": {"post": {}}, "b": {"post": {}}}}"#;
    let parts = r#"{"openapi": "3.1.0", "x-a": 0, "x-b": 0}"#;
    let response = r#"{"description": "Gone."}"#;
    let named = document(
        "3.1.0",
        r##"{"/a": {"get": {"responses": {"204": {"$ref": "#/components/responses/Gone"}}}}}"##,
        &format!(r#"{{"responses": {{"Gone": {response}}}}}"#),
    );
    let new = Limits::new();
    let cases: [(&str, &str, Limits, Limits); 5] = [
        (&operations, "/paths", new.operations(1), new.operations(2)),
        (hooks, "/webhooks", new.webhooks(1), new.webhooks(2)),
        (parts, "", new.skipped(1), new.skipped(2)),
        (parts, "", new.pointed(7), new.pointed(8)),
        (
            &named,
            "",
            new.reached(response.len() - 1),
            new.reached(response.len()),
        ),
    ];
    for (document, at, less, enough) in cases {
        let error = Contract::read_any_within(document, less).unwrap_err();
        assert_eq!(
            (error.reason(), error.at()),
            (Kind::TooLarge, at),
            "{less:?}"
        );
        assert!(
            Contract::read_any_within(document, enough).is_ok(),
            "{enough:?}"
        );
    }
    // A type is not left out for a bound that all of them pass together.
    let types = many_types(3, 0);
    for less in [new.schemas(1), new.work(1)] {
        for refused in [
            Contract::read_any_within(&types, less).map(|read| read.0),
            Contract::read_within(&types, less),
        ] {
            let error = refused.unwrap_err();
            assert_eq!(
                (error.reason(), error.at()),
                (Kind::TooLarge, ""),
                "{less:?}"
            );
        }
    }
}

/// A document of `count` operations that each answer the one response of an
/// object written in place, whose description is `long` bytes: a short
/// document of as many long types as it has operations.
fn amplified(count: usize, long: usize) -> String {
    let each: Vec<String> = (0..count)
        .map(|at| {
            format!(
                r##""/p{at}": {{"get": {{"responses": {{"200": {{"$ref": "#/components/responses/One"}}}}}}}}"##
            )
        })
        .collect();
    let says = "a".repeat(long);
    let components = format!(
        r#"{{"responses": {{"One": {{"description": "One.", "content": {{"application/json": {{"schema": {{"type": "object", "description": "{says}", "properties": {{"text": {{"type": "string"}}}}}}}}}}}}}}}}"#
    );
    document("3.1.0", &format!("{{{}}}", each.join(",")), &components)
}

/// How many bytes the types of `contract` are together.
fn long(contract: &Contract) -> usize {
    contract
        .types()
        .map(|(name, schema)| name.len().saturating_add(schema.len()))
        .sum()
}

#[test]
fn a_short_document_of_many_long_types_is_refused() {
    let document = amplified(1_000, 8 * 1024);
    assert!(document.len() < 128 * 1024);
    // Its references lead to less than is read, and its types are longer.
    const { assert!(1_000 * 9 * 1024 < Limits::REACHED) };
    let error = Contract::read_any(&document).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));
    // A document that may be twice as long may have types twice as long.
    let wider = Limits::new().bytes(Limits::BYTES * 2);
    let error = Contract::read_any_within(&document, wider).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge);
}

#[test]
fn the_types_together_are_as_long_as_the_caller_says() {
    let document = amplified(4, 64);
    let (contract, _) = Contract::read_any(&document).unwrap();
    assert_eq!(contract.types().count(), 4);
    let together = long(&contract);
    let just = Limits::new().types(together);
    assert!(Contract::read_any_within(&document, just).is_ok());
    let less = Limits::new().types(together - 1);
    let error = Contract::read_any_within(&document, less).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""));

    // So are those of a document this crate wrote, and those a contract is
    // given after, beside the ones it holds.
    let written = contract.openapi("Types", "1");
    assert!(Contract::read_within(&written, just).is_ok());
    let error = Contract::read_within(&written, less).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge);
    let note = crate::Described::new(
        "Note",
        r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#,
    );
    let noted = |limits: Limits| {
        let contract = contract.clone().within(limits);
        contract.sending(crate::Delivery::with("noted", &note))
    };
    let more = together
        + length(
            "Note",
            r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#,
        );
    assert!(noted(Limits::new().types(more)).is_ok());
    let refused = noted(Limits::new().types(more - 1)).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooLarge);
}

#[test]
fn what_is_read_again_once_a_type_is_left_out_is_charged_to_one_bound() {
    // Two types that do not read, one after the other, beside one that does.
    let good = r#"{"type":"object"}"#;
    let bad = r#"{"type":"nope"}"#;
    let components = format!(r#"{{"schemas": {{"Bad1": {bad}, "Bad2": {bad}, "Good": {good}}}}}"#);
    let document = document("3.1.0", "{}", &components);
    let second = length("Bad2", bad) + length("Good", good);
    let third = length("Good", good);
    let just = Limits::new().reached(second + third);
    let (contract, skipped) = Contract::read_any_within(&document, just).unwrap();
    assert_eq!((contract.types().count(), skipped.len()), (1, 2));
    for less in [second + third - 1, second, second - 1] {
        let error = Contract::read_any_within(&document, Limits::new().reached(less)).unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::TooLarge, ""), "{less}");
    }
}

/// The dearest document at each of two limits, the second twice the first:
/// its types are read a few times each, and as often whatever their length
/// and however many operations name one, so what is allowed twice costs
/// twice, and not four times.
#[test]
fn a_document_costs_in_proportion_to_what_is_allowed() {
    let cost = |operations: usize, bytes: usize| {
        let document = amplified(operations, bytes);
        let limits = Limits::new().types(operations * (bytes + 256));
        crate::contract::read_since();
        let (contract, _) = Contract::read_any_within(&document, limits).unwrap();
        assert_eq!(contract.types().count(), operations);
        (crate::contract::read_since(), long(&contract))
    };
    for (operations, bytes) in [(16, 1024), (16, 2048), (64, 1024)] {
        // Each is taken, read as one model with the others, and looked at for
        // what is an object. The model writes a name and a schema in quotes.
        let (read, types) = cost(operations, bytes);
        let quoted = operations * 8 + 16;
        assert!(read >= types, "{operations} of {bytes}: {read} of {types}");
        assert!(
            read <= types * 3 + quoted,
            "{operations} of {bytes}: {read} of {types}"
        );
    }
}

#[test]
fn a_part_many_operations_read_is_listed_once() {
    let paths = format!(
        r#"{{"/notes/{{id}}": {{
            "parameters": [{{"name": "id", "in": "path", "required": true, "description": "Which.", "schema": {{"type": "integer"}}}}],
            "get": {{{GONE}}}, "put": {{{GONE}}}, "delete": {{{GONE}}}
        }}}}"#
    );
    let (contract, skipped) = Contract::read_any(&document("3.0.3", &paths, "{}")).unwrap();
    assert_eq!(contract.operations().len(), 3);
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1notes~1{id}/parameters/0/description", "unheld"),
            (
                "/paths/~1notes~1{id}/parameters/0/schema",
                "parameter_schema"
            ),
        ]
    );
}
