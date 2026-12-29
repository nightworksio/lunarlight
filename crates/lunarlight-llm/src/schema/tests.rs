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
    // Two schemas are one where they are written alike and named alike.
    assert_eq!(schema, Schema::new(object(json!({}))).unwrap());
    assert_ne!(schema, schema.clone().named("other").unwrap());
    let string = object(json!({ "a": { "type": "string" } }));
    assert_ne!(schema, Schema::new(string).unwrap());
    assert!(schema.named(&"a".repeat(MOST_NAME)).is_ok());
}

/// Each of `cases`, a schema and the keyword it is refused by, refused at
/// `at`.
fn each_refused(at: &str, cases: Vec<(Value, &str)>) {
    for (schema, keyword) in cases {
        let shown = schema.to_string();
        assert_eq!(
            refused_at(schema),
            (at.to_owned(), keyword.to_owned()),
            "{shown}"
        );
    }
}

#[test]
fn a_root_that_is_no_strict_object_is_refused_by_its_keyword() {
    each_refused(
        "",
        vec![
            (json!(true), "type"),
            (
                json!({ "type": "array", "items": { "type": "string" } }),
                "type",
            ),
            (json!({ "type": ["object", "null"] }), "type"),
            (
                json!({ "type": "object", "properties": {}, "required": [] }),
                "additionalProperties",
            ),
            (
                json!({ "type": "object", "properties": {}, "additionalProperties": true, "required": [] }),
                "additionalProperties",
            ),
            (
                json!({ "type": "object", "properties": {}, "additionalProperties": false }),
                "required",
            ),
            (
                json!({ "type": "object", "required": [], "additionalProperties": false }),
                "properties",
            ),
            (
                json!({ "type": "object", "properties": { "a": { "type": "string" } }, "required": [], "additionalProperties": false }),
                "required",
            ),
            (
                json!({ "type": "object", "properties": { "a": { "type": "string" } }, "required": ["a", "a"], "additionalProperties": false }),
                "required",
            ),
            (
                json!({ "type": "object", "properties": {}, "required": [1], "additionalProperties": false }),
                "required",
            ),
        ],
    );
}

#[test]
fn a_keyword_outside_the_subset_is_refused_where_it_is() {
    let property = |schema: Value| object(json!({ "a": schema }));
    each_refused(
        "/properties/a",
        vec![
            (
                property(json!({ "type": "string", "minLength": 1 })),
                "minLength",
            ),
            (
                property(json!({ "type": "string", "format": "email" })),
                "format",
            ),
            (
                property(json!({ "oneOf": [{ "type": "string" }] })),
                "oneOf",
            ),
            (property(json!({})), "type"),
            (property(json!(1)), "type"),
            (
                property(json!({ "type": "string", "description": 3 })),
                "description",
            ),
            (property(json!({ "type": "object", "$defs": {} })), "$defs"),
            (property(json!({ "type": "string", "items": {} })), "items"),
            (property(json!({ "type": "array" })), "items"),
            (
                property(json!({ "type": "array", "items": [{ "type": "string" }] })),
                "items",
            ),
        ],
    );
}

#[test]
fn a_type_or_a_choice_outside_the_subset_is_refused_where_it_is() {
    let property = |schema: Value| object(json!({ "a": schema }));
    each_refused(
        "/properties/a",
        vec![
            (property(json!({ "type": "date" })), "type"),
            (property(json!({ "type": ["string", "number"] })), "type"),
            (property(json!({ "type": ["null", "null"] })), "type"),
            (property(json!({ "type": ["string"] })), "type"),
            (property(json!({ "type": "string", "anyOf": [] })), "type"),
            (property(json!({ "anyOf": [] })), "anyOf"),
            (
                property(json!({ "anyOf": [{ "type": "string" }], "items": {} })),
                "items",
            ),
            (property(json!({ "$ref": "#/$defs/missing" })), "$ref"),
            (
                property(json!({ "$ref": "https://example.com/schema" })),
                "$ref",
            ),
            (
                property(json!({ "$ref": "#/$defs/x", "type": "string" })),
                "type",
            ),
        ],
    );
}

#[test]
fn an_enum_is_a_list_of_distinct_texts_of_a_string() {
    let property = |schema: Value| object(json!({ "a": schema }));
    each_refused(
        "/properties/a",
        vec![
            (property(json!({ "type": "string", "enum": [] })), "enum"),
            (property(json!({ "type": "string", "enum": "x" })), "enum"),
            (
                property(json!({ "type": "string", "enum": ["x", "x"] })),
                "enum",
            ),
            (
                property(json!({ "type": "string", "enum": ["x", null] })),
                "enum",
            ),
            (property(json!({ "type": "string", "enum": [1] })), "enum"),
            (property(json!({ "type": "number", "enum": [1] })), "enum"),
        ],
    );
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
    let values: Vec<String> = (0..MOST_ENUM).map(|index| format!("v{index}")).collect();
    assert!(Schema::new(object(json!({ "a": { "type": "string", "enum": values } }))).is_ok());
    let values: Vec<String> = (0..=MOST_ENUM).map(|index| format!("v{index}")).collect();
    assert_eq!(
        refused_at(object(json!({ "a": { "type": "string", "enum": values } }))).1,
        "enum"
    );
    let most: Map<String, Value> = (0..MOST_PROPERTIES)
        .map(|index| (format!("p{index}"), json!({ "type": "boolean" })))
        .collect();
    assert!(Schema::new(object(Value::Object(most))).is_ok());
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
    // `type` is held before `enum`, as JSON Schema's keywords are applied
    // in one order.
    assert_eq!(
        off(&|a| a["priority"] = json!(1)),
        pair("/priority", "type")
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
        off(&|a| a["reason"]["extra/key"] = json!(1)),
        pair("/reason", "additionalProperties")
    );
    assert_eq!(
        off(&|a| a["extra/key"] = json!(1)),
        pair("", "additionalProperties")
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

#[test]
fn a_key_the_model_wrote_is_never_part_of_a_place() {
    let schema = Schema::new(object(json!({ "a": { "type": "string" } }))).unwrap();
    let leaked = schema
        .check(&json!({ "a": "b", "password=hunter2hunter2": 1 }))
        .unwrap_err();
    assert_eq!(
        (leaked.at(), leaked.keyword()),
        (Some(""), Some("additionalProperties"))
    );
    let shown = format!("{leaked} {leaked:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    let long = "k".repeat(100_000);
    let error = schema.check(&json!({ "a": "b", long: 1 })).unwrap_err();
    assert!(error.to_string().len() < 200);
}

/// A schema whose `$defs` are `depth` unions of `width` members, each
/// member but the last a string of another value and the last the next
/// union, so a value is tried against `width` to the `depth` schemas.
fn unions(width: usize, depth: usize) -> Value {
    let mut defs = Map::new();
    for level in 0..depth {
        let members: Vec<Value> = (0..width)
            .map(|member| {
                if member.saturating_add(1) == width && level.saturating_add(1) < depth {
                    json!({ "$ref": format!("#/$defs/u{}", level.saturating_add(1)) })
                } else {
                    json!({ "type": "string", "enum": [format!("v{level}-{member}")] })
                }
            })
            .collect();
        defs.insert(format!("u{level}"), json!({ "anyOf": members }));
    }
    let mut schema = object(json!({ "a": { "$ref": "#/$defs/u0" } }));
    schema["$defs"] = Value::Object(defs);
    schema
}

#[test]
fn unions_that_multiply_through_references_are_refused() {
    // Each member that is the next union tries the value against all of
    // its own: width, then width + width - 1, and so on.
    assert!(
        Schema::new(unions(6, 8)).is_ok(),
        "a chain adds, it does not multiply"
    );
    let mut fan = object(json!({ "a": { "$ref": "#/$defs/u0" } }));
    let mut defs = Map::new();
    for level in 0_usize..8 {
        let next = if level == 7 {
            json!({ "type": "string" })
        } else {
            json!({ "$ref": format!("#/$defs/u{}", level.saturating_add(1)) })
        };
        defs.insert(format!("u{level}"), json!({ "anyOf": vec![next; 6] }));
    }
    fan["$defs"] = Value::Object(defs);
    let error = Schema::new(fan).unwrap_err();
    assert_eq!(error.reason(), Kind::BadSchema);
    assert_eq!(error.keyword(), Some("anyOf"));
    let mut wide =
        object(json!({ "a": { "anyOf": vec![json!({ "type": "string" }); MOST_TRIALS] } }));
    assert!(Schema::new(wide.clone()).is_ok());
    wide["properties"]["a"]["anyOf"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "boolean" }));
    assert_eq!(
        refused_at(wide),
        ("/properties/a".to_owned(), "anyOf".to_owned())
    );
}

#[test]
fn a_check_takes_no_more_steps_than_it_has() {
    // Every value of an answer, at every count of steps: a check that
    // passes within some steps passes within more, gives the same answer as
    // one with every step, and one with too few is too costly, never off
    // the schema at a place it did not reach.
    let schema = Schema::new(object(json!({
        "items": { "type": "array", "items": { "anyOf": [{ "type": "string" }, { "type": "integer" }] } }
    })))
    .unwrap();
    for count in 0..12 {
        let mut items: Vec<Value> = (0..count).map(|index| json!(index)).collect();
        if count % 3 == 2 {
            items.push(json!(true));
        }
        let answer = json!({ "items": items });
        let whole = schema.check(&answer).map_err(|error| error.reason());
        let mut passed = false;
        for steps in 1..64 {
            let bounded = schema
                .check_within(&answer, steps)
                .map_err(|error| error.reason());
            if bounded == Err(Kind::TooCostly) {
                assert!(!passed, "{count} values passed in fewer than {steps} steps");
            } else {
                passed = true;
                assert_eq!(bounded, whole, "{count} values in {steps} steps");
            }
        }
        assert!(passed, "{count} values take fewer than 64 steps");
    }
    let long: Vec<Value> = (0..1_000).map(|index| json!(index)).collect();
    assert_eq!(
        schema
            .check_within(&json!({ "items": long }), 500)
            .unwrap_err()
            .reason(),
        Kind::TooCostly
    );
}

#[test]
fn an_enum_past_the_bound_is_refused_before_it_is_compared() {
    let many = vec![json!("same"); 40_000];
    assert_eq!(
        refused_at(object(json!({ "a": { "type": "string", "enum": many } }))),
        ("/properties/a".to_owned(), "enum".to_owned())
    );
    assert_eq!(
        refused_at(object(
            json!({ "a": { "type": ["string", "null"], "enum": [null, "x", null] } })
        )),
        ("/properties/a".to_owned(), "enum".to_owned())
    );
    assert!(
        Schema::new(object(
            json!({ "a": { "type": ["string", "null"], "enum": [null, "x"] } })
        ))
        .is_ok()
    );
}

/// A string is looked up in an `enum` at once: every value of a long list
/// is found, wherever it is listed, a value of another type is not, and
/// `null` only where it is listed. The same list, reached through two
/// references, and two lists, each answer for their own values.
#[test]
fn an_answer_s_strings_are_found_in_a_long_enum_and_nothing_else_is() {
    let values: Vec<String> = (0..500).map(|n| format!("value-{n:03}")).collect();
    let mut schema = object(json!({
        "first": { "type": "array", "items": { "$ref": "#/$defs/long" } },
        "again": { "type": "array", "items": { "$ref": "#/$defs/long" } },
        "other": { "type": ["string", "null"], "enum": ["value-000", null] },
    }));
    schema["$defs"] = json!({ "long": { "type": "string", "enum": values } });
    let schema = Schema::new(schema).unwrap();
    let answer = |first: Value, again: Value, other: Value| json!({ "first": first, "again": again, "other": other });
    let every = json!(values);
    assert!(
        schema
            .check(&answer(every.clone(), every.clone(), json!(null)))
            .is_ok()
    );
    let off = |answer: Value| schema.check(&answer).unwrap_err().at().map(str::to_owned);
    for (wrong, at) in [
        (
            answer(json!(["value-499", "value-500"]), json!([]), json!(null)),
            "/first/1",
        ),
        (
            answer(json!([]), json!(["value-1"]), json!("value-000")),
            "/again/0",
        ),
        (answer(json!([]), json!([7]), json!(null)), "/again/0"),
        (answer(json!([]), json!([]), json!("value-499")), "/other"),
    ] {
        assert_eq!(off(wrong), Some(at.to_owned()));
    }
    // Each of 1,000 strings takes eleven steps however long the list is,
    // the schema of the items, the definition it names and the lookup, a
    // step for each of the string's nine characters, where a walk along the
    // list would take thousands.
    let many = json!(vec![values.last().cloned(); 1_000]);
    assert!(
        schema
            .check_within(&answer(many, json!([]), json!(null)), 12_000)
            .is_ok()
    );
}

#[test]
fn a_name_or_a_string_looked_up_takes_a_step_for_each_character() {
    // One for the object, ten for `abcdefghij` as `required` looks it up
    // and ten as `properties` does, one for the property's schema, eleven
    // for its string looked up in the `enum`, and ten for the answer's
    // name among the schema's.
    let schema = Schema::new(object(json!({
        "abcdefghij": { "type": "string", "enum": ["abcdefghijk"] }
    })))
    .unwrap();
    let answer = json!({ "abcdefghij": "abcdefghijk" });
    assert_eq!(
        schema.check_within(&answer, 42).unwrap_err().reason(),
        Kind::TooCostly
    );
    assert!(schema.check_within(&answer, 43).is_ok());
}

#[test]
fn a_reference_names_its_definition_by_its_percent_escapes_read() {
    let mut spaced = object(json!({ "a": { "$ref": "#/$defs/two%20words" } }));
    spaced["$defs"] = json!({ "two words": { "type": "string" } });
    let schema = Schema::new(spaced).unwrap();
    assert!(schema.check(&json!({ "a": "x" })).is_ok());
    assert_eq!(
        schema.check(&json!({ "a": 1 })).unwrap_err().at(),
        Some("/a")
    );
    let mut written = object(json!({ "a": { "$ref": "#/$defs/two%20words" } }));
    written["$defs"] = json!({ "two%20words": { "type": "string" } });
    assert_eq!(
        refused_at(written),
        ("/properties/a".to_owned(), "$ref".to_owned())
    );
    let mut broken = object(json!({ "a": { "$ref": "#/$defs/100%" } }));
    broken["$defs"] = json!({ "100%": { "type": "string" } });
    assert_eq!(
        refused_at(broken),
        ("/properties/a".to_owned(), "$ref".to_owned())
    );
}

/// A definition is walked once, where it is first reached, and its height
/// is held to the bounds again at every other place that names it: eight
/// objects deep fits below the root and not three objects down.
#[test]
fn a_reference_that_fits_where_it_is_first_reached_is_refused_deeper_down() {
    let mut deep = json!({ "type": "string" });
    for _ in 0..8 {
        deep = object(json!({ "x": deep }));
    }
    let reference = || json!({ "$ref": "#/$defs/deep" });
    let mut schema = object(json!({
        "a": reference(),
        "b": object(json!({ "c": object(json!({ "d": reference() })) })),
    }));
    schema["$defs"] = json!({ "deep": deep });
    assert_eq!(
        refused_at(schema.clone()),
        (
            "/properties/b/properties/c/properties/d".to_owned(),
            "$ref".to_owned()
        )
    );
    schema["properties"]["b"] = object(json!({ "c": reference() }));
    schema["required"] = json!(["a", "b"]);
    assert!(Schema::new(schema).is_ok());
}

/// A reference counts the schemas of its definition below the place it is
/// at: 29 arrays and a string, one property down, reach the bound and do
/// not pass it, and one array deeper they do.
#[test]
fn a_reference_takes_as_many_schemas_as_the_bound_and_no_more() {
    let mut deep = json!({ "type": "string" });
    for _ in 0..MOST_SCHEMA_DEPTH - 3 {
        deep = json!({ "type": "array", "items": deep });
    }
    let reference = || json!({ "$ref": "#/$defs/deep" });
    let mut schema = object(json!({ "a": reference() }));
    schema["$defs"] = json!({ "deep": deep });
    assert!(Schema::new(schema.clone()).is_ok());
    schema["properties"]["b"] = json!({ "type": "array", "items": reference() });
    schema["required"] = json!(["a", "b"]);
    assert_eq!(
        refused_at(schema),
        ("/properties/b/items".to_owned(), "$ref".to_owned())
    );
}

#[test]
fn a_schema_shows_what_is_written_and_its_name_but_not_what_the_checker_read() {
    let schema = Schema::new(object(json!({ "a": { "type": "string" } })))
        .unwrap()
        .named("triage")
        .unwrap();
    assert_eq!(
        format!("{schema:?}"),
        format!(
            "Schema {{ value: {:?}, canonical: {:?}, name: \"triage\", .. }}",
            schema.value, schema.canonical
        )
    );
}
