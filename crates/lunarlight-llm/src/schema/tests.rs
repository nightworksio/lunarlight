use serde_json::json;

use super::*;

/// An object of `properties`, each required, and no other.
fn object(properties: Value) -> Value {
    let names: Vec<String> = properties
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    let mut schema = json!({
        "type": "object",
        "required": names,
        "additionalProperties": false,
    });
    schema["properties"] = properties;
    schema
}

fn refused_at(schema: Value) -> (String, String) {
    let error = Schema::new(schema).unwrap_err();
    assert_eq!(error.reason(), Kind::BadSchema);
    (
        error.at().unwrap().to_owned(),
        error.keyword().unwrap().to_owned(),
    )
}

#[test]
fn a_strict_schema_of_every_construct_is_taken() {
    let schema = json!({
        "type": "object",
        "title": "Triage",
        "description": "How urgent an issue is.",
        "$defs": {
            "label": { "type": "string", "description": "A label." },
            "unused": { "type": "boolean" }
        },
        "properties": {
            "priority": { "type": "string", "enum": ["high", "low"] },
            "labels": { "type": "array", "items": { "$ref": "#/$defs/label" } },
            "note": { "type": ["string", "null"] },
            "score": { "anyOf": [{ "type": "number" }, { "type": "null" }] },
            "count": { "type": "integer" },
            "reason": object(json!({ "said": { "type": "string" } })),
        },
        "required": ["priority", "labels", "note", "score", "count", "reason"],
        "additionalProperties": false,
    });
    let taken = Schema::new(schema.clone()).unwrap();
    assert_eq!(taken.value(), &schema);
    assert_eq!(taken.name(), DEFAULT_NAME);
    assert_eq!(
        taken.clone().named("triage-1_a").unwrap().name(),
        "triage-1_a"
    );
}

#[test]
fn a_name_is_what_every_provider_takes() {
    let schema = Schema::new(object(json!({}))).unwrap();
    for name in ["", "with space", "punkt.", "é", &"a".repeat(MOST_NAME + 1)] {
        assert_eq!(
            schema.clone().named(name).unwrap_err().reason(),
            Kind::BadName,
            "{name}"
        );
    }
    assert!(schema.named(&"a".repeat(MOST_NAME)).is_ok());
}

#[test]
fn a_schema_outside_the_subset_is_refused_by_its_place_and_keyword() {
    let cases: Vec<(Value, &str, &str)> = vec![
        (json!(true), "", "type"),
        (
            json!({ "type": "array", "items": { "type": "string" } }),
            "",
            "type",
        ),
        (json!({ "type": ["object", "null"] }), "", "type"),
        (
            json!({ "type": "object", "properties": {}, "required": [] }),
            "",
            "additionalProperties",
        ),
        (
            json!({ "type": "object", "properties": {}, "additionalProperties": true, "required": [] }),
            "",
            "additionalProperties",
        ),
        (
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            "",
            "required",
        ),
        (
            json!({ "type": "object", "required": [], "additionalProperties": false }),
            "",
            "properties",
        ),
        (
            json!({ "type": "object", "properties": { "a": { "type": "string" } }, "required": [], "additionalProperties": false }),
            "",
            "required",
        ),
        (
            json!({ "type": "object", "properties": { "a": { "type": "string" } }, "required": ["a", "a"], "additionalProperties": false }),
            "",
            "required",
        ),
        (
            json!({ "type": "object", "properties": {}, "required": [1], "additionalProperties": false }),
            "",
            "required",
        ),
        (
            object(json!({ "a": { "type": "string", "minLength": 1 } })),
            "/properties/a",
            "minLength",
        ),
        (
            object(json!({ "a": { "type": "string", "format": "email" } })),
            "/properties/a",
            "format",
        ),
        (
            object(json!({ "a": { "oneOf": [{ "type": "string" }] } })),
            "/properties/a",
            "oneOf",
        ),
        (object(json!({ "a": {} })), "/properties/a", "type"),
        (object(json!({ "a": 1 })), "/properties/a", "type"),
        (
            object(json!({ "a": { "type": "date" } })),
            "/properties/a",
            "type",
        ),
        (
            object(json!({ "a": { "type": ["string", "number"] } })),
            "/properties/a",
            "type",
        ),
        (
            object(json!({ "a": { "type": ["null", "null"] } })),
            "/properties/a",
            "type",
        ),
        (
            object(json!({ "a": { "type": ["string"] } })),
            "/properties/a",
            "type",
        ),
        (
            object(json!({ "a": { "type": "string", "anyOf": [] } })),
            "/properties/a",
            "type",
        ),
        (
            object(json!({ "a": { "anyOf": [] } })),
            "/properties/a",
            "anyOf",
        ),
        (
            object(json!({ "a": { "anyOf": [{ "type": "string" }], "items": {} } })),
            "/properties/a",
            "items",
        ),
        (
            object(json!({ "a": { "type": "string", "enum": [] } })),
            "/properties/a",
            "enum",
        ),
        (
            object(json!({ "a": { "type": "string", "enum": "x" } })),
            "/properties/a",
            "enum",
        ),
        (
            object(json!({ "a": { "type": "string", "enum": ["x", "x"] } })),
            "/properties/a",
            "enum",
        ),
        (
            object(json!({ "a": { "type": "string", "enum": ["x", null] } })),
            "/properties/a",
            "enum",
        ),
        (
            object(json!({ "a": { "type": "string", "enum": [1] } })),
            "/properties/a",
            "enum",
        ),
        (
            object(json!({ "a": { "type": "number", "enum": [1] } })),
            "/properties/a",
            "enum",
        ),
        (
            object(json!({ "a": { "type": "string", "items": {} } })),
            "/properties/a",
            "items",
        ),
        (
            object(json!({ "a": { "type": "array" } })),
            "/properties/a",
            "items",
        ),
        (
            object(json!({ "a": { "type": "array", "items": [{ "type": "string" }] } })),
            "/properties/a",
            "items",
        ),
        (
            object(json!({ "a": { "type": "string", "description": 3 } })),
            "/properties/a",
            "description",
        ),
        (
            object(json!({ "a": { "$ref": "#/$defs/missing" } })),
            "/properties/a",
            "$ref",
        ),
        (
            object(json!({ "a": { "$ref": "https://example.com/schema" } })),
            "/properties/a",
            "$ref",
        ),
        (
            object(json!({ "a": { "$ref": "#/$defs/x", "type": "string" } })),
            "/properties/a",
            "type",
        ),
        (
            object(json!({ "a": { "type": "object", "$defs": {} } })),
            "/properties/a",
            "$defs",
        ),
    ];
    for (schema, at, keyword) in cases {
        let shown = schema.to_string();
        assert_eq!(
            refused_at(schema),
            (at.to_owned(), keyword.to_owned()),
            "{shown}"
        );
    }
}

#[test]
fn a_schema_reached_from_itself_is_refused() {
    let mut schema = object(json!({ "tree": { "$ref": "#/$defs/node" } }));
    schema["$defs"] = json!({
        "node": object(json!({ "children": { "type": "array", "items": { "$ref": "#/$defs/node" } } }))
    });
    assert_eq!(
        refused_at(schema),
        (
            "/$defs/node/properties/children/items".to_owned(),
            "$ref".to_owned()
        )
    );
    let mut both = object(json!({ "a": { "$ref": "#/$defs/a" } }));
    both["$defs"] = json!({ "a": { "$ref": "#/$defs/b" }, "b": { "$ref": "#/$defs/a" } });
    assert_eq!(refused_at(both), ("/$defs/b".to_owned(), "$ref".to_owned()));
    let mut odd = object(json!({}));
    odd["$defs"] = json!({ "a/b": { "type": "string" } });
    assert_eq!(
        refused_at(odd),
        ("/$defs/a~1b".to_owned(), "$defs".to_owned())
    );
    let mut listed = object(json!({}));
    listed["$defs"] = json!([]);
    assert_eq!(refused_at(listed), (String::new(), "$defs".to_owned()));
}

#[test]
fn a_definition_used_twice_is_walked_once_and_counted_once() {
    let mut schema = object(json!({
        "a": { "$ref": "#/$defs/pair" },
        "b": { "$ref": "#/$defs/pair" },
    }));
    schema["$defs"] = json!({ "pair": { "anyOf": [{ "type": "string" }, { "type": "null" }] } });
    assert!(Schema::new(schema).is_ok());
}

#[test]
fn nesting_past_the_bound_is_refused() {
    let mut deep = json!({ "type": "string" });
    for _ in 0..MOST_NESTING {
        deep = object(json!({ "a": deep }));
    }
    assert!(Schema::new(deep.clone()).is_ok());
    let deeper = object(json!({ "a": deep }));
    let (at, keyword) = refused_at(deeper);
    assert_eq!(keyword, "properties");
    assert!(at.starts_with("/properties/a"), "{at}");
    let mut arrays = json!({ "type": "string" });
    for _ in 0..MOST_SCHEMA_DEPTH {
        arrays = json!({ "type": "array", "items": arrays });
    }
    // The schema past the bound is refused by its own form, before it is
    // read.
    let (at, keyword) = refused_at(object(json!({ "a": arrays })));
    assert_eq!(keyword, "type");
    assert!(at.ends_with("/items"), "{at}");
}

#[test]
fn a_definition_counts_its_height_wherever_it_is_used() {
    let mut chain = object(json!({ "a": { "$ref": "#/$defs/d0" } }));
    let mut defs = Map::new();
    for index in 0..MOST_NESTING {
        defs.insert(
            format!("d{index}"),
            object(json!({ "next": { "$ref": format!("#/$defs/d{}", index + 1) } })),
        );
    }
    defs.insert(format!("d{MOST_NESTING}"), json!({ "type": "string" }));
    chain["$defs"] = Value::Object(defs.clone());
    let (_, keyword) = refused_at(chain);
    assert!(
        ["properties", "$ref"].contains(&keyword.as_str()),
        "{keyword}"
    );
    // The same definitions, reached from a shallower use first, still count
    // their height where the deeper use reaches them.
    let mut shallow = object(json!({
        "near": { "$ref": "#/$defs/d5" },
        "far": object(json!({ "deeper": object(json!({ "a": { "$ref": "#/$defs/d1" } })) })),
    }));
    shallow["$defs"] = Value::Object(defs);
    assert!(Schema::new(shallow).is_err());
}

#[test]
fn too_many_unions_or_values_or_properties_are_refused() {
    let unions: Map<String, Value> = (0..=MOST_UNIONS)
        .map(|index| (format!("p{index}"), json!({ "type": ["string", "null"] })))
        .collect();
    assert_eq!(refused_at(object(Value::Object(unions))).1, "type");
    let any: Map<String, Value> = (0..=MOST_UNIONS)
        .map(|index| {
            (
                format!("p{index}"),
                json!({ "anyOf": [{ "type": "string" }] }),
            )
        })
        .collect();
    assert_eq!(refused_at(object(Value::Object(any))).1, "anyOf");
    let values: Vec<String> = (0..=MOST_ENUM).map(|index| format!("v{index}")).collect();
    assert_eq!(
        refused_at(object(json!({ "a": { "type": "string", "enum": values } }))).1,
        "enum"
    );
    let many: Map<String, Value> = (0..=MOST_PROPERTIES)
        .map(|index| (format!("p{index}"), json!({ "type": "boolean" })))
        .collect();
    assert_eq!(
        refused_at(object(Value::Object(many))),
        (String::new(), "properties".to_owned())
    );
}

#[test]
fn an_answer_is_checked_as_json_schema_reads_it() {
    let mut schema = object(json!({
        "priority": { "type": ["string", "null"], "enum": ["high", "low", null] },
        "labels": { "type": "array", "items": { "$ref": "#/$defs/label" } },
        "score": { "anyOf": [{ "type": "integer" }, { "type": "boolean" }] },
        "reason": object(json!({ "said": { "type": "string" } })),
        "nothing": { "type": "null" },
    }));
    schema["$defs"] = json!({ "label": { "type": "string", "enum": ["bug", "docs"] } });
    let schema = Schema::new(schema).unwrap();
    let good = json!({
        "priority": null, "labels": ["bug"], "score": 3.0,
        "reason": { "said": "x" }, "nothing": null
    });
    assert!(schema.check(&good).is_ok());
    let off = |change: &dyn Fn(&mut Value)| {
        let mut answer = good.clone();
        change(&mut answer);
        let error = schema.check(&answer).unwrap_err();
        assert_eq!(error.reason(), Kind::OffSchema);
        (
            error.at().unwrap().to_owned(),
            error.keyword().unwrap().to_owned(),
        )
    };
    let pair = |at: &str, keyword: &str| (at.to_owned(), keyword.to_owned());
    assert_eq!(
        off(&|a| a["priority"] = json!("soon")),
        pair("/priority", "enum")
    );
    assert_eq!(
        off(&|a| a["priority"] = json!(1)),
        pair("/priority", "enum")
    );
    assert_eq!(
        off(&|a| a["labels"] = json!(["bug", "art"])),
        pair("/labels/1", "enum")
    );
    assert_eq!(
        off(&|a| a["labels"] = json!("bug")),
        pair("/labels", "type")
    );
    assert_eq!(off(&|a| a["score"] = json!(1.5)), pair("/score", "anyOf"));
    assert_eq!(
        off(&|a| a["reason"]["said"] = json!(false)),
        pair("/reason/said", "type")
    );
    assert_eq!(off(&|a| a["nothing"] = json!(0)), pair("/nothing", "type"));
    assert_eq!(
        off(&|a| {
            a.as_object_mut().unwrap().remove("labels");
        }),
        pair("/labels", "required")
    );
    assert_eq!(
        off(&|a| a["extra/key"] = json!(1)),
        pair("/extra~1key", "additionalProperties")
    );
    assert_eq!(off(&|a| *a = json!([])), pair("", "type"));
    assert!(schema.check(&json!({ "priority": "low", "labels": [], "score": true, "reason": { "said": "" }, "nothing": null })).is_ok());
}

#[test]
fn an_integer_has_no_fraction_however_it_is_written() {
    let schema = Schema::new(object(json!({ "n": { "type": "integer" } }))).unwrap();
    for n in [json!(0), json!(-4), json!(u64::MAX), json!(2.0), json!(1e3)] {
        assert!(schema.check(&json!({ "n": n })).is_ok(), "{n}");
    }
    for n in [json!(0.5), json!("1"), json!(null)] {
        assert!(schema.check(&json!({ "n": n })).is_err(), "{n}");
    }
}
