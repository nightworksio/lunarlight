use lunarlight_typed::Described;

use super::*;
use crate::testing::{NewNote, notes};
use crate::{Carrier, Client, Language};

mod declined;
mod forms;
mod lists;
mod refused;

/// The document of a contract of one operation that reads a body of one
/// type and answers nothing.
const SMALL: &str = r##"{
  "openapi": "3.1.1",
  "info": {
    "title": "Notes",
    "version": "1.0.0"
  },
  "jsonSchemaDialect": "https://json-schema.org/draft/2020-12/schema",
  "paths": {
    "/notes/{id}": {
      "put": {
        "operationId": "replaceNote",
        "description": "Writes the note anew.",
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "schema": {
              "type": "string"
            }
          },
          {
            "name": "if-version",
            "in": "query",
            "required": false,
            "schema": {
              "type": "string"
            }
          }
        ],
        "requestBody": {
          "required": true,
          "content": {
            "application/json": {
              "schema": {
                "$ref": "#/components/schemas/NewNote"
              }
            }
          }
        },
        "responses": {
          "204": {
            "description": "No content."
          },
          "default": {
            "description": "A problem, as RFC 9457 writes one.",
            "content": {
              "application/problem+json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "type": {
                      "type": "string"
                    },
                    "title": {
                      "type": "string"
                    },
                    "status": {
                      "type": "integer"
                    },
                    "detail": {
                      "type": "string"
                    },
                    "instance": {
                      "type": "string"
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  },
  "components": {
    "schemas": {
      "NewNote": {
        "type": "object",
        "properties": {
          "text": {
            "type": "string"
          }
        },
        "required": [
          "text"
        ],
        "additionalProperties": false
      }
    }
  }
}"##;

/// The error and its place that `document` is not read back with.
fn unread(document: &str) -> (Kind, String) {
    let error = Contract::read(document).unwrap_err();
    (error.reason(), error.at().to_owned())
}

/// The document of the contract of notes, with `from` written as `to`.
fn changed(from: &str, to: &str) -> String {
    let document = notes().openapi("Notes", "1.0.0");
    assert!(document.contains(from), "{from}");
    document.replacen(from, to, 1)
}

#[test]
fn a_contract_is_written_as_openapi_3_1() {
    let contract = Contract::new()
        .with(
            Operation::put("replace note", "/notes/{id}")
                .doc("Writes the note anew.")
                .query("if-version", false)
                .body::<NewNote>(),
        )
        .unwrap();
    assert_eq!(contract.openapi("Notes", "1.0.0"), SMALL);
}

#[test]
fn a_reference_to_a_type_names_its_component() {
    let document = notes().openapi("Notes", "1.0.0");
    assert!(document.contains(r##""$ref": "#/components/schemas/Owner""##));
    assert!(document.contains(r##""$ref": "#/components/schemas/Note""##));
    assert!(!document.contains("#/$defs/"));
}

/// A note whose example holds what reads as a reference, and is data.
struct Exemplified;

impl crate::Typed for Exemplified {
    const NAME: &str = "Exemplified";
    const SCHEMA: &str = r##"{"type": "object", "examples": [{"$ref": "#/$defs/Note"}], "properties": {"a": {"default": {"$ref": "#/components/schemas/Note"}}}}"##;
}

#[test]
fn a_reference_held_as_data_is_written_and_read_as_it_is() {
    let contract = Contract::new()
        .with(Operation::get("show", "/a").answers::<Exemplified>(200))
        .unwrap();
    let document = contract.openapi("A", "1");
    assert!(
        document.contains(r##""$ref": "#/$defs/Note""##),
        "{document}"
    );
    let read = Contract::read(&document).unwrap();
    assert_eq!(read.openapi("A", "1"), document);
}

#[test]
fn the_operations_of_one_path_are_written_under_it_in_their_order() {
    let document = notes().openapi("Notes", "1.0.0");
    let show = document.find(r#""operationId": "showNote""#).unwrap();
    let forget = document.find(r#""operationId": "forgetNote""#).unwrap();
    let write = document.find(r#""operationId": "writeNote""#).unwrap();
    assert!(show < forget && forget < write);
    assert_eq!(document.matches(r#""/notes/{id}": {"#).count(), 1);
}

#[test]
fn a_document_written_reads_back_as_its_contract() {
    let contract = notes();
    let document = contract.openapi("Notes", "1.0.0");
    let read = Contract::read(&document).unwrap();
    assert_eq!(read.openapi("Notes", "1.0.0"), document);
    assert_eq!(read.model(), contract.model());
    let names: Vec<&str> = read.operations().iter().map(Operation::name).collect();
    assert_eq!(names, ["showNote", "forgetNote", "writeNote", "draw"]);
    let shown = &read.operations()[0];
    assert_eq!(shown.what(), Some("The note of this id."));
    let success = &shown.successes()[0];
    assert_eq!((success.status(), success.answer()), (200, Some("Note")));
    let written = &read.operations()[2];
    assert_eq!(written.body_type(), Some("NewNote"));
    assert_eq!(written.queries(), contract.operations()[1].queries());
    let success = &read.operations()[1].successes()[0];
    assert_eq!((success.status(), success.answer()), (204, None));
}

#[test]
fn a_document_of_no_type_and_no_path_is_an_empty_contract() {
    let read = Contract::read(r#"{"openapi": "3.1.0"}"#).unwrap();
    assert_eq!(read, Contract::new());
    let written = Contract::new().openapi("Nothing", "0");
    assert_eq!(Contract::read(&written).unwrap(), Contract::new());
}

#[test]
fn what_is_not_json_with_each_key_once_or_not_of_openapi_3_1_is_unread() {
    assert_eq!(unread("{"), (Kind::Unread, String::new()));
    assert_eq!(
        unread(r#"{"openapi": "3.1.0", "openapi": "3.1.0"}"#),
        (Kind::Unread, String::new())
    );
    assert_eq!(
        unread(r#"{"openapi": "3.0.3"}"#),
        (Kind::Unread, "/openapi".to_owned())
    );
    assert_eq!(
        unread(r#"{"swagger": "2.0"}"#),
        (Kind::Unread, "/openapi".to_owned())
    );
}

#[test]
fn parts_that_are_not_objects_are_unread() {
    assert_eq!(
        unread(r#"{"openapi": "3.1.0", "paths": []}"#),
        (Kind::Unread, "/paths".to_owned())
    );
    assert_eq!(
        unread(r#"{"openapi": "3.1.0", "components": {"schemas": 1}}"#),
        (Kind::Unread, "/components/schemas".to_owned())
    );
    assert_eq!(
        unread(r#"{"openapi": "3.1.0", "paths": {"/a": 1}}"#),
        (Kind::Unread, "/paths/~1a".to_owned())
    );
}

#[test]
fn a_path_that_holds_more_than_its_operations_is_unread() {
    let document = changed(r#""/notes": {"#, r#""/notes": {"summary": "Notes.","#);
    assert_eq!(
        unread(&document),
        (Kind::Unread, "/paths/~1notes/summary".to_owned())
    );
}

#[test]
fn an_operation_without_its_name_or_responses_is_unread() {
    let document = changed(r#""operationId": "forgetNote","#, "");
    assert_eq!(
        unread(&document),
        (Kind::Unread, "/paths/~1notes~1{id}/delete".to_owned())
    );
    let document = changed(
        "\"204\": {\n            \"description\": \"No content.\"\n          },",
        "",
    );
    assert_eq!(
        unread(&document),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}/delete/responses".to_owned()
        )
    );
    let document = changed(r#""responses": {"#, r#""answers": {"#);
    assert_eq!(
        unread(&document),
        (Kind::Unread, "/paths/~1notes~1{id}/get".to_owned())
    );
}

#[test]
fn a_parameter_of_a_header_or_a_path_that_may_be_left_out_is_unread() {
    let document = changed(r#""in": "query""#, r#""in": "header""#);
    assert_eq!(
        unread(&document),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}/get/parameters/1".to_owned()
        )
    );
    let document = changed(
        r#""in": "path",
            "required": true"#,
        r#""in": "path",
            "required": false"#,
    );
    assert_eq!(
        unread(&document),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}/get/parameters/0".to_owned()
        )
    );
    let document = changed(r#""parameters": ["#, r#""parameters": {}, "x": ["#);
    assert_eq!(
        unread(&document),
        (
            Kind::Unread,
            "/paths/~1notes~1{id}/get/parameters".to_owned()
        )
    );
}

#[test]
fn a_body_not_required_or_of_another_media_is_unread() {
    let at = "/paths/~1notes/post/requestBody";
    let document = changed(
        r#""required": true,
          "content""#,
        r#""required": false,
          "content""#,
    );
    assert_eq!(unread(&document), (Kind::Unread, at.to_owned()));
    let document = changed(
        r##""application/json": {
              "schema": {
                "$ref": "#/components/schemas/NewNote""##,
        r##""text/plain": {
              "schema": {
                "$ref": "#/components/schemas/NewNote""##,
    );
    assert_eq!(
        unread(&document),
        (Kind::Unread, format!("{at}/content/text~1plain"))
    );
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r##""$ref": "#/$defs/NewNote""##,
    );
    assert_eq!(
        unread(&document),
        (Kind::Unread, format!("{at}/content/application~1json"))
    );
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r##""$ref": "#/components/schemas/NewNote", "type": "object""##,
    );
    assert_eq!(
        unread(&document),
        (Kind::Schema, "WriteNoteBody".to_owned())
    );
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r#""$ref": 1"#,
    );
    assert_eq!(
        unread(&document),
        (Kind::Schema, "WriteNoteBody".to_owned())
    );
    let document = changed(
        r##""content": {
            "application/json": {
              "schema": {
                "$ref": "#/components/schemas/NewNote""##,
        r##""content": {
            "application/xml": {}, "application/json": {
              "schema": {
                "$ref": "#/components/schemas/NewNote""##,
    );
    assert_eq!(unread(&document), (Kind::Unread, format!("{at}/content")));
    let document = changed(
        r#""required": true,
          "content": {"#,
        r#""required": true, "x": {"#,
    );
    assert_eq!(unread(&document), (Kind::Unread, at.to_owned()));
}

#[test]
fn a_status_that_is_none_or_no_success_is_unread() {
    let at = "/paths/~1notes~1{id}/delete/responses";
    let document = changed(r#""204": {"#, r#""204": {}, "300": {"#);
    assert_eq!(unread(&document), (Kind::Unread, format!("{at}/300")));
    let document = changed(r#""204": {"#, r#""199": {}, "204": {"#);
    assert_eq!(unread(&document), (Kind::Unread, format!("{at}/199")));
    let document = changed(r#""204": {"#, r#""404": {"#);
    assert_eq!(unread(&document), (Kind::Unread, format!("{at}/404")));
    let document = changed(r#""204": {"#, r#""2XX": {"#);
    assert_eq!(unread(&document), (Kind::Unread, format!("{at}/2XX")));
}

#[test]
fn an_unknown_method_is_unread_and_unknown_keys_elsewhere_are_passed_over() {
    let document = changed(r#""delete": {"#, r#""remove": {"#);
    assert_eq!(
        unread(&document),
        (Kind::Unread, "/paths/~1notes~1{id}/remove".to_owned())
    );
    let document = changed(
        r#""jsonSchemaDialect""#,
        r#""servers": [], "jsonSchemaDialect""#,
    );
    assert_eq!(
        Contract::read(&document).unwrap(),
        Contract::read(&notes().openapi("Notes", "1.0.0")).unwrap()
    );
    let document = changed(
        r#""operationId": "draw","#,
        r#""operationId": "draw", "tags": ["shapes"],"#,
    );
    assert!(Contract::read(&document).is_ok());
}

#[test]
fn an_operation_read_is_taken_as_any_is() {
    let document = changed(r#""operationId": "draw""#, r#""operationId": "showNote""#);
    let error = Contract::read(&document).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Repeated, "showNote"));
}

#[test]
fn a_schema_s_null_boolean_and_number_are_written_and_read_as_they_are() {
    let document = crate::testing::everything().openapi("Things", "1");
    let level = "\"level\": {\n            \"enum\": [\n              null,\n              true,\n              1,\n              \"high\"\n            ]\n          }";
    assert!(document.contains(level), "{document}");
    let read = Contract::read(&document).unwrap();
    assert_eq!(read.openapi("Things", "1"), document);
}

#[test]
fn each_status_of_success_is_written_and_read_back_with_its_answer() {
    let operation = Operation::post("archive note", "/notes/{id}/archive")
        .answers::<crate::testing::Note>(200)
        .answers_nothing(202)
        .answers::<NewNote>(203);
    let contract = Contract::new().with(operation).unwrap();
    let document = contract.openapi("Notes", "1.0.0");
    let tree = parse(&document, &Options::new()).unwrap();
    let responses = ["paths", "/notes/{id}/archive", "post", "responses"]
        .into_iter()
        .try_fold(tree.root(), |node, key| node.get(key.into()))
        .unwrap();
    let statuses: Vec<&str> = object(responses).unwrap().iter().map(Node::name).collect();
    assert_eq!(statuses, ["200", "202", "203", "default"]);
    let read = Contract::read(&document).unwrap();
    assert_eq!(
        read.operations()[0].successes(),
        contract.operations()[0].successes()
    );
    assert_eq!(read.openapi("Notes", "1.0.0"), document);
}

#[test]
fn an_answer_written_in_place_among_several_is_named_after_its_status() {
    let place = r##"{"$ref": "#/components/schemas/Note"}"##;
    let inline =
        r##"{"type": "object", "properties": {"note": {"$ref": "#/components/schemas/Note"}}}"##;
    let answer = |schema: &str| {
        format!(
            r#"{{"description": "The answer.", "content": {{"application/json": {{"schema": {schema}}}}}}}"#
        )
    };
    let document = changed(
        r#""204": {
            "description": "No content."
          }"#,
        &format!(
            r#""200": {}, "202": {}, "204": {{"description": "No content."}}"#,
            answer(inline),
            answer(place)
        ),
    );
    let contract = Contract::read(&document).unwrap();
    let forget = &contract.operations()[1];
    let answered: Vec<(u16, Option<&str>)> = forget
        .successes()
        .iter()
        .map(|success| (success.status(), success.answer()))
        .collect();
    assert_eq!(
        answered,
        [
            (200, Some("ForgetNoteAnswer200")),
            (202, Some("Note")),
            (204, None)
        ]
    );
}

#[test]
fn a_type_written_in_place_is_named_after_its_operation() {
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r##""type": "object", "properties": {"note": {"$ref": "#/components/schemas/Note"}, "of": {"const": {"$ref": "#/components/schemas/Note"}}}"##,
    );
    let refused = unread(&document);
    assert_eq!(refused, (Kind::Schema, "WriteNoteBody".to_owned()));
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r##""type": "object", "properties": {"note": {"$ref": "#/components/schemas/Note"}}"##,
    )
    .replacen(
        r##""schema": {
                  "$ref": "#/components/schemas/Note"
                }"##,
        r##""schema": {"oneOf": [{"$ref": "#/components/schemas/Note"}, {"$ref": "#/components/schemas/Shape"}]}"##,
        1,
    );
    let contract = Contract::read(&document).unwrap();
    let named: Vec<(&str, Option<&str>, Option<&str>)> = contract
        .operations()
        .iter()
        .map(|operation| {
            let answer = operation.successes()[0].answer();
            (operation.name(), operation.body_type(), answer)
        })
        .collect();
    assert_eq!(
        named,
        [
            ("showNote", None, Some("ShowNoteAnswer")),
            ("forgetNote", None, None),
            ("writeNote", Some("WriteNoteBody"), Some("Note")),
            ("draw", Some("Shape"), None),
        ]
    );
    let body = contract.types().find(|(name, _)| *name == "WriteNoteBody");
    assert_eq!(
        body.map(|(_, schema)| schema),
        Some(r##"{"type":"object","properties":{"note":{"$ref":"#/$defs/Note"}}}"##)
    );
    // Written again, each is a component of its own name, and reads back so.
    let again = contract.openapi("Notes", "1.0.0");
    assert_eq!(Contract::read(&again).unwrap(), contract);
}

#[test]
fn an_object_of_one_member_written_in_place_is_named_after_it_by_each_client() {
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r#""oneOf": [
            {"type": "object", "properties": {"indexer-protocol": {"type": "string"}}, "required": ["indexer-protocol"]},
            {"type": "object", "properties": {"service-user": {"type": "string"}}, "required": ["service-user"]}
        ]"#,
    );
    let contract = Contract::read(&document).unwrap();
    let files = Client::new(Language::Php).files(&contract).unwrap();
    let client = files.iter().find(|file| file.path == "Client.php").unwrap();
    let classes =
        r"\Contract\Types\WriteNoteBodyIndexerProtocol|\Contract\Types\WriteNoteBodyServiceUser";
    assert!(
        client.text.contains(&format!("{classes} $body")),
        "{}",
        client.text
    );
    let again = contract.openapi("Notes", "1.0.0");
    assert_eq!(Contract::read(&again).unwrap(), contract);
}

#[test]
fn a_component_named_as_no_language_writes_a_type_keeps_its_name() {
    for (name, token) in [("new-note", "new-note"), ("new/note~", "new~1note~0")] {
        let document = notes()
            .openapi("Notes", "1.0.0")
            .replace("\"NewNote\"", &format!("\"{name}\""))
            .replace("/schemas/NewNote\"", &format!("/schemas/{token}\""));
        let contract = Contract::read(&document).unwrap();
        let body = contract.operations().iter().find_map(Operation::body_type);
        assert_eq!(body, Some(name));
        // Written again, the component keeps its name, and reads back so.
        let again = contract.openapi("Notes", "1.0.0");
        assert!(again.contains(&format!("\"$ref\": \"#/components/schemas/{token}\"")));
        assert!(again.contains(&format!("\"{name}\": {{")));
        assert_eq!(Contract::read(&again).unwrap(), contract);
        let files = Client::new(Language::Rust).files(&contract).unwrap();
        let client = files.iter().find(|file| file.path == "client.rs").unwrap();
        assert!(
            client.text.contains("body: &super::types::NewNote"),
            "{}",
            client.text
        );
    }
    let deeper = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r##""$ref": "#/components/schemas/NewNote/properties/text""##,
    );
    assert_eq!(
        unread(&deeper),
        (
            Kind::Unread,
            "/paths/~1notes/post/requestBody/content/application~1json".to_owned()
        )
    );
}

#[test]
fn an_operation_told_no_answer_reads_back_as_the_one_it_was() {
    let contract = Contract::new()
        .with(Operation::delete("forgetNote", "/notes/{id}"))
        .unwrap();
    let read = Contract::read(&contract.openapi("Notes", "1.0.0")).unwrap();
    assert_eq!(read, contract);
}

#[test]
fn a_repeated_query_is_written_as_a_list_of_strings_and_read_back() {
    let find = Operation::get("find", "/notes")
        .query_repeated("tag", true)
        .query("text", false);
    let contract = Contract::new().with(find).unwrap();
    let document = contract.openapi("Notes", "1.0.0");
    assert!(
        document.contains(
            r#""schema": {
              "type": "array",
              "items": {
                "type": "string"
              }
            }"#
        ),
        "{document}"
    );
    let read = Contract::read(&document).unwrap();
    assert_eq!(
        read.operations()[0].queries(),
        contract.operations()[0].queries()
    );
    let at = "/paths/~1notes/get/parameters/0";
    for (from, to) in [
        (
            r#""required": true,"#,
            r#""required": true, "style": "spaceDelimited","#,
        ),
        (
            r#""required": true,"#,
            r#""required": true, "explode": false,"#,
        ),
        (
            r#""items": {
                "type": "string""#,
            r#""items": {
                "type": "integer""#,
        ),
    ] {
        assert!(document.contains(from), "{from}");
        let changed = document.replacen(from, to, 1);
        assert_eq!(unread(&changed), (Kind::Unread, at.to_owned()), "{to}");
    }
    let formed = document.replacen(
        r#""required": true,"#,
        r#""required": true, "style": "form", "explode": true,"#,
        1,
    );
    assert_eq!(Contract::read(&formed).unwrap(), read);
}

/// A contract of a public operation and another, guarded by `credential`.
fn guarded(carrier: Carrier) -> Contract {
    Contract::new()
        .with(Operation::post("signIn", "/sessions").public())
        .and_then(|contract| contract.with(Operation::delete("forgetNote", "/notes/{id}")))
        .and_then(|contract| contract.guarded_by(carrier))
        .unwrap()
}

/// The document of the contract [`guarded`] by a header, as JSON for a test
/// to change.
fn guarded_json() -> serde_json::Value {
    let document = guarded(Carrier::header("X-Token")).openapi("Notes", "1.0.0");
    serde_json::from_str(&document).unwrap()
}

#[test]
fn a_credential_is_written_as_the_scheme_every_operation_but_a_public_one_requires() {
    let document = guarded_json();
    assert_eq!(
        document["security"],
        serde_json::json!([{ "credential": [] }])
    );
    assert_eq!(
        document["components"]["securitySchemes"],
        serde_json::json!({ "credential": { "type": "apiKey", "in": "header", "name": "x-token" } })
    );
    assert_eq!(
        document["paths"]["/sessions"]["post"]["security"],
        serde_json::json!([])
    );
    assert!(
        document["paths"]["/notes/{id}"]["delete"]
            .get("security")
            .is_none()
    );
    let bearer = guarded(Carrier::bearer()).openapi("Notes", "1.0.0");
    let bearer: serde_json::Value = serde_json::from_str(&bearer).unwrap();
    assert_eq!(
        bearer["components"]["securitySchemes"]["credential"],
        serde_json::json!({ "type": "http", "scheme": "bearer" })
    );
    let open: serde_json::Value = serde_json::from_str(&notes().openapi("Notes", "1.0.0")).unwrap();
    assert!(open.get("security").is_none());
    assert!(open["components"].get("securitySchemes").is_none());
}

#[test]
fn a_guarded_contract_and_its_public_operations_read_back_as_they_were() {
    for carrier in [Carrier::header("X-Token"), Carrier::bearer()] {
        let contract = guarded(carrier);
        let read = Contract::read(&contract.openapi("Notes", "1.0.0")).unwrap();
        assert_eq!(read, contract);
    }
    let public = Contract::new()
        .with(Operation::post("signIn", "/sessions").public())
        .unwrap();
    assert_eq!(
        Contract::read(&public.openapi("Notes", "1.0.0")).unwrap(),
        public
    );
}

#[test]
fn a_requirement_of_the_scheme_itself_or_of_none_is_read_as_a_document_writes_it() {
    let read = |document: &serde_json::Value| Contract::read(&document.to_string()).unwrap();
    let mut named = guarded_json();
    named["paths"]["/notes/{id}"]["delete"]["security"] = serde_json::json!([{ "credential": [] }]);
    named["components"]["securitySchemes"]["credential"] =
        serde_json::json!({ "type": "http", "scheme": "Bearer", "bearerFormat": "JWT" });
    let contract = read(&named);
    assert_eq!(contract.carrier(), Some(&Carrier::bearer()));
    let public: Vec<(&str, bool)> = contract
        .operations()
        .iter()
        .map(|operation| (operation.name(), operation.is_public()))
        .collect();
    assert_eq!(public, [("forgetNote", false), ("signIn", true)]);
    let mut none = guarded_json();
    none["security"] = serde_json::json!([]);
    assert_eq!(read(&none).carrier(), None);
    let mut unrequired = guarded_json();
    unrequired.as_object_mut().unwrap().remove("security");
    assert_eq!(read(&unrequired).carrier(), None);
}

#[test]
fn a_requirement_or_a_scheme_a_document_does_not_write_is_unread() {
    let refused = |change: &dyn Fn(&mut serde_json::Value), at: &str| {
        let mut document = guarded_json();
        change(&mut document);
        assert_eq!(
            unread(&document.to_string()),
            (Kind::Unread, at.to_owned()),
            "{at}"
        );
    };
    refused(
        &|document| document["security"] = serde_json::json!({}),
        "/security",
    );
    refused(
        &|document| {
            document["security"] = serde_json::json!([{ "credential": [] }, { "other": [] }]);
        },
        "/security",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{}]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([[]]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{ "credential": ["notes"] }]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{ "credential": {} }]),
        "/security/0",
    );
    refused(
        &|document| document["security"] = serde_json::json!([{ "other": [] }]),
        "/security",
    );
    refused(
        &|document| {
            document["components"]
                .as_object_mut()
                .unwrap()
                .remove("securitySchemes");
        },
        "/security",
    );
    let scheme = "/components/securitySchemes/credential";
    for written in [
        serde_json::json!({ "type": "apiKey", "in": "query", "name": "token" }),
        serde_json::json!({ "type": "apiKey", "in": "header" }),
        serde_json::json!({ "type": "http", "scheme": "basic" }),
        serde_json::json!({ "type": "http" }),
        serde_json::json!({ "type": "oauth2", "flows": {} }),
        serde_json::json!({ "in": "header", "name": "token" }),
    ] {
        refused(
            &|document| document["components"]["securitySchemes"]["credential"] = written.clone(),
            scheme,
        );
    }
    refused(
        &|document| {
            document["paths"]["/notes/{id}"]["delete"]["security"] =
                serde_json::json!([{ "other": [] }]);
        },
        "/paths/~1notes~1{id}/delete/security",
    );
    refused(
        &|document| {
            document["paths"]["/notes/{id}"]["delete"]["security"] = serde_json::json!("none");
        },
        "/paths/~1notes~1{id}/delete/security",
    );
}

#[test]
fn a_credential_of_a_header_no_client_sends_it_in_is_refused_as_it_is_read() {
    let mut document = guarded_json();
    document["components"]["securitySchemes"]["credential"]["name"] =
        serde_json::json!("Content-Type");
    let error = Contract::read(&document.to_string()).unwrap_err();
    assert_eq!(error.reason(), Kind::Header);
}

/// The contract of one operation that writes a note, its body checked or
/// not.
fn writing(checked: bool) -> Contract {
    let operation = Operation::post("write note", "/notes")
        .body::<NewNote>()
        .answers::<crate::testing::Note>(201);
    let operation = if checked {
        operation.checked()
    } else {
        operation
    };
    Contract::new().with(operation).unwrap()
}

#[test]
fn a_checked_body_s_answer_names_each_place_and_is_read_back() {
    let contract = writing(true);
    assert!(contract.operations()[0].is_checked());
    let document = contract.openapi("Notes", "1.0.0");
    let tree = parse(&document, &Options::new()).unwrap();
    let responses = ["paths", "/notes", "post", "responses"]
        .into_iter()
        .try_fold(tree.root(), |node, key| node.get(key.into()))
        .unwrap();
    let statuses: Vec<&str> = object(responses).unwrap().iter().map(Node::name).collect();
    assert_eq!(statuses, ["201", "422", "default"]);
    let schema = ["422", "content", "application/problem+json", "schema"]
        .into_iter()
        .try_fold(responses, |node, key| node.get(key.into()))
        .unwrap();
    let written: String = schema.raw().split_whitespace().collect();
    assert_eq!(
        written,
        concat!(
            r#"{"type":"object","properties":{"type":{"type":"string"},"title":{"type":"string"},"#,
            r#""status":{"type":"integer"},"detail":{"type":"string"},"instance":{"type":"string"},"#,
            r#""errors":{"type":"array","items":{"type":"object","properties":{"#,
            r#""pointer":{"type":"string"},"reason":{"type":"string"}},"required":["pointer","reason"]}},"#,
            r#""errors_cut":{"type":"boolean"}},"required":["errors","errors_cut"]}"#,
        )
    );
    // What is read back is checked too, and is written and read as itself:
    // its operation is named as a document names one, and its types are
    // held as they were read.
    let read = Contract::read(&document).unwrap();
    assert!(read.operations()[0].is_checked());
    let again = read.openapi("Notes", "1.0.0");
    assert_eq!(Contract::read(&again).unwrap(), read);
}

#[test]
fn a_body_that_is_not_checked_has_no_answer_of_its_places() {
    let contract = writing(false);
    assert!(!contract.operations()[0].is_checked());
    let document = contract.openapi("Notes", "1.0.0");
    assert!(!document.contains("\"422\""));
    assert!(!document.contains("errors_cut"));
    let read = Contract::read(&document).unwrap();
    assert!(!read.operations()[0].is_checked());
    let unread = Contract::new()
        .with(Operation::get("show note", "/notes/{id}").checked())
        .unwrap();
    assert!(!unread.operations()[0].is_checked(), "it reads no body");
    assert!(!unread.openapi("Notes", "1.0.0").contains("\"422\""));
}

#[test]
fn an_answer_of_422_that_names_no_places_is_no_part_of_a_contract() {
    let document = writing(true).openapi("Notes", "1.0.0");
    let other = document.replacen("\"errors\": {", "\"faults\": {", 1);
    assert_ne!(other, document);
    let error = Contract::read(&other).unwrap_err();
    assert_eq!(error.reason(), Kind::Unread);
    assert_eq!(error.at(), "/paths/~1notes/post/responses/422");
}

/// The contract of one operation whose body names a format of a string and
/// the width of a whole number.
fn contacts() -> Contract {
    let body = Described::new(
        "Contact",
        r#"{"type": "object", "properties": {"mail": {"type": "string", "format": "email"}, "age": {"type": "integer", "format": "uint8"}}}"#,
    );
    Contract::new()
        .with(Operation::post("add contact", "/contacts").body_with(&body))
        .unwrap()
}

#[test]
fn a_document_read_keeps_each_format_it_names_whoever_knows_it() {
    let document = contacts().openapi("Contacts", "1.0.0");
    assert!(document.contains(r#""format": "email""#), "{document}");
    assert!(document.contains(r#""format": "uint8""#), "{document}");
    // A format no one knows, and one of another type.
    let stranger = document
        .replacen(r#""format": "email""#, r#""format": "phone""#, 1)
        .replacen(r#""format": "uint8""#, r#""format": "email""#, 1);
    let read = Contract::read(&stranger).unwrap();
    let contact = read.types().find(|(name, _)| *name == "Contact");
    assert_eq!(
        contact.map(|(_, schema)| schema),
        Some(
            r#"{"type":"object","properties":{"mail":{"type":"string","format":"phone"},"age":{"type":"integer","format":"email"}}}"#
        )
    );
    // Written again it names them still, and reads back as it was.
    let again = read.openapi("Contacts", "1.0.0");
    assert!(again.contains(r#""format": "phone""#), "{again}");
    assert_eq!(Contract::read(&again).unwrap(), read);
}

#[test]
fn a_type_written_in_place_in_a_document_keeps_a_format_no_one_knows() {
    let document = changed(
        r##""$ref": "#/components/schemas/NewNote""##,
        r#""type": "object", "properties": {"at": {"type": "string", "format": "phone"}}"#,
    );
    let contract = Contract::read(&document).unwrap();
    let body = contract.types().find(|(name, _)| *name == "WriteNoteBody");
    assert_eq!(
        body.map(|(_, schema)| schema),
        Some(r#"{"type":"object","properties":{"at":{"type":"string","format":"phone"}}}"#)
    );
}

#[test]
fn a_type_declared_beside_a_document_read_is_held_to_the_formats_known() {
    let stranger = contacts().openapi("Contacts", "1.0.0").replacen(
        r#""format": "email""#,
        r#""format": "phone""#,
        1,
    );
    let call = Described::new(
        "Call",
        r#"{"type": "object", "properties": {"to": {"type": "string", "format": "phone"}}}"#,
    );
    let error = Contract::read(&stranger)
        .unwrap()
        .with(Operation::post("call", "/calls").body_with(&call))
        .unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Format, "Call"));
    // The type the document named is held already, and is taken as it was
    // read where an operation declared names it again by the same schema.
    let contact = Described::new(
        "Contact",
        r#"{"type":"object","properties":{"mail":{"type":"string","format":"phone"},"age":{"type":"integer","format":"uint8"}}}"#,
    );
    let kept = Contract::read(&stranger)
        .unwrap()
        .with(Operation::post("change contact", "/contacts/changed").body_with(&contact));
    assert!(kept.is_ok());
}
