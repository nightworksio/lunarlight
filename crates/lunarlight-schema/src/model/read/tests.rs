use super::*;
use crate::Limits;

/// The model of the documents, the first of them the entry.
fn models(documents: &[(&str, &str)]) -> Result<Model, Error> {
    let entry = documents.first().map_or("", |(name, _)| *name);
    Schema::read_all(entry, documents, Limits::new())
        .unwrap()
        .model()
}

/// The model of one schema.
fn model(schema: &str) -> Model {
    models(&[("", schema)]).unwrap()
}

/// The type of one schema.
fn entry(schema: &str) -> Type {
    model(schema).entry
}

/// Where reading the model of `schema` is refused.
fn refused(schema: &str) -> (&'static str, String, Option<String>) {
    let error = models(&[("", schema)]).unwrap_err();
    (
        error.kind(),
        error.at().to_owned(),
        error.keyword().map(str::to_owned),
    )
}

fn inline(shape: Shape) -> Type {
    Type::Inline(Box::new(shape))
}

/// A field as a caller outside the crate builds one.
fn field(name: &str, ty: Type, required: bool) -> Field {
    Field::new(name.to_owned(), ty, required)
}

fn string() -> Type {
    Type::String(None)
}

fn named(name: &str) -> Type {
    Type::Named(name.to_owned())
}

fn words(values: &[&str]) -> Type {
    Type::Enum(
        values
            .iter()
            .map(|value| Constant::String((*value).to_owned()))
            .collect(),
    )
}

#[test]
fn a_field_left_out_is_told_from_one_that_is_null() {
    let ty = entry(
        r#"{
            "type": "object",
            "properties": {
                "id": {"type": "integer", "format": "int64"},
                "name": {"type": ["string", "null"], "description": "Shown"},
                "note": {"type": "string"}
            },
            "required": ["id", "name"],
            "additionalProperties": false
        }"#,
    );
    let mut name = field("name", Type::Nullable(Box::new(string())), true);
    name.doc = Some("Shown".to_owned());
    assert_eq!(
        ty,
        inline(Shape::Struct(Struct::new(
            vec![
                field("id", Type::Integer(Some("int64".to_owned())), true),
                name,
                field("note", string(), false),
            ],
            Rest::Closed,
        )))
    );
}

#[test]
fn a_definition_is_a_named_type_and_a_reference_names_it() {
    let model = model(
        r##"{
            "$defs": {"Pet": {"type": "object", "properties": {"name": {"type": "string"}}, "description": "A pet"}},
            "type": "array",
            "items": {"$ref": "#/$defs/Pet"}
        }"##,
    );
    assert_eq!(model.entry(), &Type::List(Box::new(named("Pet"))));
    assert_eq!(
        model.definitions(),
        [Definition {
            name: "Pet".to_owned(),
            doc: Some("A pet".to_owned()),
            shape: Shape::Struct(Struct {
                fields: vec![field("name", string(), false)],
                rest: Rest::Open,
            }),
        }]
    );
    assert!(model.definition("Pet").is_some());
    assert!(model.definition("Cat").is_none());
}

#[test]
fn the_fields_beside_a_union_join_every_branch_and_a_constant_tags_them() {
    let model = model(
        r##"{
            "$defs": {"Panel": {
                "properties": {"title": {"type": "string"}},
                "required": ["title"],
                "oneOf": [
                    {"properties": {"kind": {"const": "text"}, "body": {"type": "string"}}, "required": ["kind", "body"]},
                    {"properties": {"kind": {"const": "image"}, "url": {"type": "string", "format": "uri"}}, "required": ["kind"], "description": "An image"}
                ]
            }},
            "$ref": "#/$defs/Panel"
        }"##,
    );
    assert_eq!(model.entry(), &named("Panel"));
    let panel = model.definition("Panel").unwrap();
    assert_eq!(
        panel.shape,
        Shape::Tagged(Tagged {
            tag: "kind".to_owned(),
            variants: vec![
                Variant {
                    value: "text".to_owned(),
                    doc: None,
                    fields: Struct {
                        fields: vec![
                            field("title", string(), true),
                            field("body", string(), true)
                        ],
                        rest: Rest::Open,
                    },
                },
                Variant {
                    value: "image".to_owned(),
                    doc: Some("An image".to_owned()),
                    fields: Struct {
                        fields: vec![
                            field("title", string(), true),
                            field("url", Type::String(Some("uri".to_owned())), false),
                        ],
                        rest: Rest::Open,
                    },
                },
            ],
        })
    );
}

#[test]
fn a_constant_two_branches_hold_tags_nothing_apart() {
    assert_eq!(
        entry(
            r#"{"oneOf": [
                {"properties": {"kind": {"const": "a"}, "x": {"type": "string"}}, "required": ["kind"]},
                {"properties": {"kind": {"const": "a"}, "y": {"type": "integer"}}, "required": ["kind"]}
            ]}"#
        ),
        inline(Shape::Untagged(vec![
            inline(Shape::Struct(Struct {
                fields: vec![
                    field("kind", words(&["a"]), true),
                    field("x", string(), false)
                ],
                rest: Rest::Open,
            })),
            inline(Shape::Struct(Struct {
                fields: vec![
                    field("kind", words(&["a"]), true),
                    field("y", Type::Integer(None), false)
                ],
                rest: Rest::Open,
            })),
        ]))
    );
    let tagged = entry(
        r#"{"oneOf": [
            {"properties": {"kind": {"const": "a"}, "type": {"const": "t"}}, "required": ["kind", "type"]},
            {"properties": {"kind": {"const": "a"}, "type": {"const": "u"}}, "required": ["kind", "type"]}
        ]}"#,
    );
    let Type::Inline(shape) = tagged else {
        panic!("a union written in place");
    };
    let Shape::Tagged(union) = *shape else {
        panic!("a tagged union");
    };
    assert_eq!(union.tag, "type");
    let values: Vec<&str> = union
        .variants
        .iter()
        .map(|variant| variant.value.as_str())
        .collect();
    assert_eq!(values, ["t", "u"]);
}

#[test]
fn a_tag_is_read_through_the_references_a_union_is_written_as() {
    let model = model(
        r##"{
            "$defs": {
                "Circle": {
                    "type": "object",
                    "properties": {"kind": {"const": "circle"}, "radius": {"type": "number"}},
                    "required": ["kind", "radius"],
                    "description": "A circle"
                },
                "Square": {
                    "type": "object",
                    "properties": {"kind": {"const": "square"}, "side": {"type": "number"}},
                    "required": ["kind", "side"],
                    "description": "Four sides"
                },
                "Boxed": {"$ref": "#/$defs/Square"},
                "Shape": {"oneOf": [
                    {"$ref": "#/$defs/Circle"},
                    {"$ref": "#/$defs/Boxed", "description": "A square"},
                    {"properties": {"kind": {"const": "dot"}}, "required": ["kind"]}
                ]}
            },
            "$ref": "#/$defs/Shape"
        }"##,
    );
    let number = Type::Number(None);
    assert_eq!(
        model.definition("Shape").unwrap().shape,
        Shape::Tagged(Tagged {
            tag: "kind".to_owned(),
            variants: vec![
                Variant {
                    value: "circle".to_owned(),
                    doc: Some("A circle".to_owned()),
                    fields: Struct {
                        fields: vec![field("radius", number.clone(), true)],
                        rest: Rest::Open,
                    },
                },
                Variant {
                    value: "square".to_owned(),
                    doc: Some("A square".to_owned()),
                    fields: Struct {
                        fields: vec![field("side", number, true)],
                        rest: Rest::Open,
                    },
                },
                Variant {
                    value: "dot".to_owned(),
                    doc: None,
                    fields: Struct {
                        fields: Vec::new(),
                        rest: Rest::Open,
                    },
                },
            ],
        })
    );
    // Each variant's own type keeps its name, its tag among its fields.
    let Shape::Struct(circle) = &model.definition("Circle").unwrap().shape else {
        panic!("a struct");
    };
    assert_eq!(
        circle.fields.first().map(|field| &field.ty),
        Some(&words(&["circle"]))
    );
}

#[test]
fn a_union_of_references_that_tag_nothing_names_each() {
    assert_eq!(
        entry(
            r##"{"oneOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/B"}, {"$ref": "#/$defs/T"}],
            "$defs": {"A": {"type": "string"}, "B": {"properties": {"x": {}}}, "T": true}}"##
        ),
        inline(Shape::Untagged(vec![named("A"), named("B"), named("T")]))
    );
    // A reference is followed only while it is all a schema says: one with
    // a type beside it is refused where it is, and not read past to a tag.
    assert_eq!(
        refused(
            r##"{"oneOf": [
                {"$ref": "#/items"},
                {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}
            ],
            "items": {"$ref": "#/$defs/C", "type": "object"},
            "$defs": {"C": {"properties": {"kind": {"const": "a"}}, "required": ["kind"]}}}"##
        ),
        (
            "unmodelled",
            "/items/$ref".to_owned(),
            Some("$ref".to_owned())
        )
    );
    // A named schema that says more beside its reference is refused in its
    // own turn, by name, as it is when the union is read without a tag.
    assert_eq!(
        refused(
            r##"{"$defs": {
                "A": {"oneOf": [
                    {"$ref": "#/$defs/B"},
                    {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}
                ]},
                "AB": {"not": {}},
                "B": {"$ref": "#/$defs/C", "type": "object"},
                "C": {"properties": {"kind": {"const": "a"}}, "required": ["kind"]}
            }}"##
        ),
        (
            "unmodelled",
            "/$defs/AB/not".to_owned(),
            Some("not".to_owned())
        )
    );
}

#[test]
fn only_branches_that_read_as_objects_tag_a_union() {
    // The first option is a string whose `properties` would name a tag, if
    // it were read as an object; it is not, so nothing is tagged.
    let union = entry(
        r#"{"oneOf": [
            {"type": "string", "properties": {"kind": {"const": "a"}}, "required": ["kind"]},
            {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}
        ]}"#,
    );
    let Type::Inline(shape) = union else {
        panic!("a union");
    };
    assert!(matches!(*shape, Shape::Untagged(_)));
}

#[test]
fn fields_beside_a_branch_they_cannot_join_are_refused() {
    assert_eq!(
        refused(
            r##"{"properties": {"a": {}}, "oneOf": [{"$ref": "#/$defs/X"}, {"type": "object"}], "$defs": {"X": {"type": "object"}}}"##
        ),
        ("unmodelled", "/oneOf".to_owned(), Some("oneOf".to_owned()))
    );
    assert_eq!(
        refused(r#"{"properties": {"a": {}}, "anyOf": [true]}"#),
        ("unmodelled", "/anyOf".to_owned(), Some("anyOf".to_owned()))
    );
}

#[test]
fn a_union_without_a_tag_is_untagged_and_a_null_option_makes_it_nullable() {
    assert_eq!(
        entry(r#"{"oneOf": [{"type": "string"}, {"type": "integer"}]}"#),
        inline(Shape::Untagged(vec![string(), Type::Integer(None)]))
    );
    assert_eq!(
        entry(r#"{"anyOf": [{"type": "string"}, {"type": "null"}, {"type": "boolean"}]}"#),
        Type::Nullable(Box::new(inline(Shape::Untagged(vec![
            string(),
            Type::Boolean
        ]))))
    );
    let model = model(
        r##"{"oneOf": [{"type": "null"}, {"$ref": "#/$defs/Plan"}], "$defs": {"Plan": {"type": "string"}}}"##,
    );
    assert_eq!(model.entry(), &Type::Nullable(Box::new(named("Plan"))));
    assert_eq!(
        model.definition("Plan").unwrap().shape,
        Shape::Alias(string())
    );
    assert_eq!(entry(r#"{"oneOf": [{"type": "null"}]}"#), Type::Null);
}

#[test]
fn a_nullable_value_reads_the_same_whichever_order_it_is_written_in() {
    assert_eq!(
        entry(r#"{"type": ["string", "null"]}"#),
        entry(r#"{"type": ["null", "string"]}"#)
    );
    assert_eq!(entry(r#"{"type": "null"}"#), Type::Null);
    assert_eq!(
        entry(r#"{"type": ["number", "integer"]}"#),
        Type::Number(None)
    );
    assert_eq!(
        entry(r#"{"type": ["integer", "string"]}"#),
        inline(Shape::Untagged(vec![string(), Type::Integer(None)]))
    );
}

#[test]
fn a_closed_set_is_one_type_however_it_is_spelled() {
    assert_eq!(
        entry(r#"{"type": "string", "enum": ["a", "b"]}"#),
        words(&["a", "b"])
    );
    assert_eq!(
        entry(
            r#"{"oneOf": [{"type": "string", "const": "a", "description": "first"}, {"const": "b"}]}"#
        ),
        words(&["a", "b"])
    );
    assert_eq!(
        entry(r#"{"anyOf": [{"const": "a"}, {"const": "a"}]}"#),
        words(&["a"])
    );
    assert_eq!(
        entry(r#"{"enum": [null, true, 1.50]}"#),
        Type::Enum(vec![
            Constant::Null,
            Constant::Bool(true),
            Constant::Number("1.50".to_owned()),
        ])
    );
    assert_eq!(
        entry(r#"{"oneOf": [{"const": "a"}, {"type": "integer"}]}"#),
        inline(Shape::Untagged(vec![words(&["a"]), Type::Integer(None)]))
    );
    assert_eq!(
        refused(r#"{"enum": ["a", [1]]}"#),
        ("unmodelled", "/enum".to_owned(), Some("enum".to_owned()))
    );
    assert_eq!(
        refused(r#"{"const": {}}"#),
        ("unmodelled", "/const".to_owned(), Some("const".to_owned()))
    );
}

#[test]
fn a_set_of_words_is_told_from_a_set_with_something_else_beside_it() {
    assert!(words(&["a"]).is_strings());
    assert!(!words(&[]).is_strings());
    assert!(
        !Type::Enum(vec![
            Constant::String("a".to_owned()),
            Constant::Number("1".to_owned())
        ])
        .is_strings()
    );
    assert!(!string().is_strings());
}

#[test]
fn lists_tuples_and_maps_carry_what_they_hold() {
    assert_eq!(
        entry(r#"{"type": "object", "additionalProperties": {"type": "integer"}}"#),
        Type::Map(Box::new(Type::Integer(None)))
    );
    assert_eq!(
        entry(r#"{"type": "object"}"#),
        Type::Map(Box::new(Type::Any))
    );
    assert_eq!(
        entry(r#"{"additionalProperties": true}"#),
        Type::Map(Box::new(Type::Any))
    );
    assert_eq!(
        entry(r#"{"type": "object", "additionalProperties": false}"#),
        inline(Shape::Struct(Struct {
            fields: Vec::new(),
            rest: Rest::Closed,
        }))
    );
    assert_eq!(
        entry(r#"{"type": "array"}"#),
        Type::List(Box::new(Type::Any))
    );
    assert_eq!(
        entry(r#"{"items": {"type": "boolean"}}"#),
        Type::List(Box::new(Type::Boolean))
    );
    assert_eq!(
        entry(r#"{"prefixItems": [{"type": "string"}, {"type": "number"}], "items": false}"#),
        Type::Tuple(vec![string(), Type::Number(None)])
    );
    assert_eq!(
        entry(r#"{"type": "array", "prefixItems": [{"type": "string"}]}"#),
        Type::Tuple(vec![string()])
    );
    assert_eq!(
        refused(r#"{"prefixItems": [{}], "items": {}}"#),
        ("unmodelled", "/items".to_owned(), Some("items".to_owned()))
    );
}

#[test]
fn a_struct_may_type_the_members_beside_its_fields() {
    assert_eq!(
        entry(r#"{"properties": {"a": {}}, "additionalProperties": {"type": "string"}}"#),
        inline(Shape::Struct(Struct {
            fields: vec![field("a", Type::Any, false)],
            rest: Rest::Typed(Box::new(string())),
        }))
    );
}

#[test]
fn a_field_named_after_a_keyword_is_read_as_a_field() {
    assert_eq!(
        entry(
            r#"{"type": "object", "properties": {"const": {"type": "string"}}, "required": ["const"]}"#
        ),
        inline(Shape::Struct(Struct {
            fields: vec![field("const", string(), true)],
            rest: Rest::Open,
        }))
    );
}

#[test]
fn what_says_nothing_of_a_type_is_any_and_what_only_narrows_is_read_past() {
    assert_eq!(entry("{}"), Type::Any);
    assert_eq!(entry("true"), Type::Any);
    assert_eq!(
        entry(r#"{"type": "string", "minLength": 1, "pattern": "^a", "title": "T"}"#),
        string()
    );
}

#[test]
fn what_has_no_type_is_refused_by_its_name() {
    for (schema, at, keyword) in [
        (r#"{"not": {}}"#, "/not", Some("not")),
        (
            r#"{"properties": {"a": {"if": {}}}}"#,
            "/properties/a/if",
            Some("if"),
        ),
        (r#"{"contains": {}}"#, "/contains", Some("contains")),
        (
            r#"{"patternProperties": {"a": {}}}"#,
            "/patternProperties",
            Some("patternProperties"),
        ),
        (
            r#"{"propertyNames": {}}"#,
            "/propertyNames",
            Some("propertyNames"),
        ),
        (
            r#"{"dependentRequired": {}}"#,
            "/dependentRequired",
            Some("dependentRequired"),
        ),
        (
            r#"{"dependentSchemas": {}}"#,
            "/dependentSchemas",
            Some("dependentSchemas"),
        ),
        (r#"{"properties": {"a": false}}"#, "/properties/a", None),
        (r#"{"allOf": [{}, {}]}"#, "/allOf", Some("allOf")),
        (
            r#"{"allOf": [{}], "type": "string"}"#,
            "/allOf",
            Some("allOf"),
        ),
        (
            r##"{"$ref": "#/$defs/A", "type": "string", "$defs": {"A": {}}}"##,
            "/$ref",
            Some("$ref"),
        ),
        (r#"{"oneOf": [{}], "anyOf": [{}]}"#, "/anyOf", Some("anyOf")),
        (
            r##"{"oneOf": [
                {"$ref": "#/$defs/A", "properties": {"kind": {"const": "a"}}, "required": ["kind"]},
                {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}
            ], "$defs": {"A": {}}}"##,
            "/oneOf/0/$ref",
            Some("$ref"),
        ),
        (
            r##"{"oneOf": [{"$ref": "#/$defs/A", "type": "null"}, {"type": "string"}], "$defs": {"A": {}}}"##,
            "/oneOf/0/$ref",
            Some("$ref"),
        ),
        (
            r#"{"oneOf": [{"type": "null", "not": {}}, {"type": "string"}]}"#,
            "/oneOf/0/not",
            Some("not"),
        ),
        (
            r#"{"oneOf": [
                {"properties": {"kind": {"const": "a"}}, "required": ["kind"], "not": {}},
                {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}
            ]}"#,
            "/oneOf/0/not",
            Some("not"),
        ),
        (r#"{"enum": []}"#, "/enum", Some("enum")),
        (
            r#"{"properties": {"a": {"enum": []}}}"#,
            "/properties/a/enum",
            Some("enum"),
        ),
    ] {
        assert_eq!(
            refused(schema),
            ("unmodelled", at.to_owned(), keyword.map(str::to_owned)),
            "{schema}"
        );
    }
}

#[test]
fn an_all_of_with_one_entry_is_that_entry() {
    assert_eq!(
        entry(
            r##"{"allOf": [{"$ref": "#/$defs/A"}], "description": "x", "$defs": {"A": {"type": "string"}}}"##
        ),
        named("A")
    );
}

#[test]
fn a_type_that_holds_itself_needs_a_name() {
    assert_eq!(
        refused(r##"{"properties": {"next": {"$ref": "#"}}}"##),
        ("unmodelled", String::new(), None)
    );
    let model = models(&[(
        "api.json",
        r##"{"type": "object", "properties": {"next": {"$ref": "#"}}}"##,
    )])
    .unwrap();
    assert_eq!(model.entry(), &named("api"));
    assert_eq!(
        model.definition("api").unwrap().shape,
        Shape::Struct(Struct {
            fields: vec![field("next", named("api"), false)],
            rest: Rest::Open,
        })
    );
}

#[test]
fn each_document_with_a_type_of_its_own_is_named_by_its_file() {
    let model = models(&[
        ("main.json", r#"{"$ref": "defs/Panel.json"}"#),
        (
            "defs/Panel.json",
            r#"{"type": "object", "properties": {"code": {"$ref": "../Code.json"}}}"#,
        ),
        ("Code.json", r#"{"type": "string", "enum": ["a"]}"#),
        (
            "shared.json",
            r#"{"$defs": {"Id": {"type": "string"}}, "title": "Shared"}"#,
        ),
    ])
    .unwrap();
    let names: Vec<&str> = model
        .definitions()
        .iter()
        .map(|definition| definition.name.as_str())
        .collect();
    assert_eq!(names, ["Code", "Id", "Panel", "main"]);
    assert_eq!(model.entry(), &named("main"));
    assert_eq!(
        model.definition("main").unwrap().shape,
        Shape::Alias(named("Panel"))
    );
    assert_eq!(
        model.definition("Code").unwrap().shape,
        Shape::Alias(words(&["a"]))
    );
    assert_eq!(stem("a/b/c.schema.json"), "c.schema");
    assert_eq!(stem(".hidden"), ".hidden");
    assert_eq!(stem("https://example.com/Thing"), "Thing");
}

#[test]
fn two_types_of_one_name_are_refused_at_the_second() {
    assert_eq!(
        refused(r#"{"$defs": {"A": {"$defs": {"A": {}}}}}"#),
        ("duplicate", "/$defs/A/$defs/A".to_owned(), None)
    );
}

#[test]
fn types_written_in_place_are_held_to_the_nesting_the_limits_take() {
    let limits = Limits::new().nesting(1);
    let schema = Schema::read_all(
        "",
        &[("", r#"{"properties": {"a": {"properties": {"b": {}}}}}"#)],
        limits,
    )
    .unwrap();
    let error = schema.model().unwrap_err();
    assert_eq!((error.kind(), error.at()), ("too_deep", "/properties/a"));
}

#[test]
fn an_option_of_no_keywords_is_read_as_it_is_alone() {
    assert_eq!(
        entry(r#"{"oneOf": [{"type": "string"}, true]}"#),
        inline(Shape::Untagged(vec![string(), Type::Any]))
    );
}

#[test]
fn a_branch_narrows_a_field_the_union_names_beside_it() {
    let tagged = Shape::Tagged(Tagged {
        tag: "kind".to_owned(),
        variants: ["a", "b"]
            .into_iter()
            .map(|value| Variant {
                value: value.to_owned(),
                doc: None,
                fields: Struct {
                    fields: vec![field("size", Type::Integer(None), false)],
                    rest: Rest::Open,
                },
            })
            .collect(),
    });
    assert_eq!(
        entry(
            r#"{"properties": {"kind": {"type": "string"}, "size": {"type": "integer"}}, "required": ["kind"], "oneOf": [
                {"properties": {"kind": {"const": "a"}}},
                {"properties": {"kind": {"const": "b"}}}
            ]}"#
        ),
        inline(tagged.clone())
    );
    assert_eq!(
        entry(
            r#"{"oneOf": [
                {"properties": {"kind": {"enum": ["a"]}, "size": {"type": "integer"}}, "required": ["kind"]},
                {"properties": {"kind": {"enum": ["b"]}, "size": {"type": "integer"}}, "required": ["kind"]}
            ]}"#
        ),
        inline(tagged)
    );
}

#[test]
fn branches_no_tag_tells_apart_each_hold_the_fields_beside_them() {
    assert_eq!(
        entry(
            r#"{"properties": {"a": {"type": "string"}}, "required": ["a"], "anyOf": [
                {"properties": {"b": {"type": "integer"}}},
                {"properties": {"c": {"type": "boolean"}}, "additionalProperties": false}
            ]}"#
        ),
        inline(Shape::Untagged(vec![
            inline(Shape::Struct(Struct {
                fields: vec![
                    field("a", string(), true),
                    field("b", Type::Integer(None), false)
                ],
                rest: Rest::Open,
            })),
            inline(Shape::Struct(Struct {
                fields: vec![field("a", string(), true), field("c", Type::Boolean, false)],
                rest: Rest::Closed,
            })),
        ]))
    );
}

#[test]
fn a_constant_that_is_no_text_tags_nothing() {
    let kind = |value: &str| {
        inline(Shape::Struct(Struct {
            fields: vec![field(
                "kind",
                Type::Enum(vec![Constant::Number(value.to_owned())]),
                true,
            )],
            rest: Rest::Open,
        }))
    };
    assert_eq!(
        entry(
            r#"{"oneOf": [
                {"properties": {"kind": {"const": 1}}, "required": ["kind"]},
                {"properties": {"kind": {"const": 2}}, "required": ["kind"]}
            ]}"#
        ),
        inline(Shape::Untagged(vec![kind("1"), kind("2")]))
    );
}

/// The model of `schema` read within `limits`.
fn within(schema: &str, limits: Limits) -> Result<Model, Error> {
    Schema::read_all("", &[("", schema)], limits)
        .unwrap()
        .model()
}

/// Sixty schemas written in place, each referring to the next twice: a
/// type for each way down would be two to the fifty-ninth.
fn doubling() -> String {
    let mut levels: Vec<String> = (0..59)
        .zip(1..)
        .map(|(level, deeper)| {
            let next = format!(r##"{{"$ref": "#/properties/l{deeper}"}}"##);
            format!(r#""l{level}": {{"properties": {{"a": {next}, "b": {next}}}}}"#)
        })
        .collect();
    levels.push(r#""l59": {"type": "string"}"#.to_owned());
    format!(r#"{{"properties": {{{}}}}}"#, levels.join(", "))
}

#[test]
fn a_schema_reached_in_place_many_ways_is_read_once_and_its_copies_spent() {
    let error = within(&doubling(), Limits::new().work(100_000)).unwrap_err();
    assert_eq!(
        (error.kind(), error.at(), error.keyword()),
        ("too_much", "", None)
    );
    // One for each schema read, two for each field, `a` or `b`, and a
    // type's weight where it is kept and where it is written again:
    // `#/properties/b` is read once and written twice.
    let twice = r##"{"properties": {"a": {"$ref": "#/properties/b"}, "b": {"type": "string"}}}"##;
    assert_eq!(
        within(twice, Limits::new().work(16)).unwrap_err().kind(),
        "too_much"
    );
    assert_eq!(
        within(twice, Limits::new().work(17)).unwrap().entry,
        inline(Shape::Struct(Struct {
            fields: vec![field("a", string(), false), field("b", string(), false)],
            rest: Rest::Open,
        }))
    );
    // A field's doc is spent with its name, each character one.
    let documented = r#"{"properties": {"ab": {"description": "é d"}}}"#;
    assert_eq!(
        within(documented, Limits::new().work(16))
            .unwrap_err()
            .kind(),
        "too_much"
    );
    assert!(within(documented, Limits::new().work(17)).is_ok());
}

#[test]
fn a_type_written_again_is_held_to_the_nesting_where_it_is_written() {
    // `c` is read one deep and reaches one deeper; `d` reaches it two
    // deeper than itself, through `e`; `f` reaches `d` one deeper again.
    let schema = r##"{"properties": {
        "c": {"properties": {"x": {}}},
        "d": {"properties": {"e": {"$ref": "#/properties/c"}, "g": {}}},
        "f": {"$ref": "#/properties/d"}
    }}"##;
    let at = |nesting: usize| {
        within(schema, Limits::new().nesting(nesting))
            .map(|model| model.entry)
            .map_err(|error| (error.kind(), error.at().to_owned()))
    };
    let deepest = Err(("too_deep", "/properties/c/properties/x".to_owned()));
    assert_eq!(at(3), Err(("too_deep", "/properties/c".to_owned())));
    assert_eq!(at(4), deepest);
    assert_eq!(at(5), deepest);
    let c = inline(Shape::Struct(Struct {
        fields: vec![field("x", Type::Any, false)],
        rest: Rest::Open,
    }));
    let d = inline(Shape::Struct(Struct {
        fields: vec![field("e", c.clone(), false), field("g", Type::Any, false)],
        rest: Rest::Open,
    }));
    assert_eq!(
        at(6),
        Ok(inline(Shape::Struct(Struct {
            fields: vec![
                field("c", c, false),
                field("d", d.clone(), false),
                field("f", d, false)
            ],
            rest: Rest::Open,
        })))
    );
}

#[test]
fn a_type_weighs_each_type_field_variant_and_constant_and_each_character() {
    assert_eq!(weight(&Type::Any), 1);
    assert_eq!(weight(&Type::Null), 1);
    assert_eq!(weight(&Type::Boolean), 1);
    assert_eq!(weight(&Type::String(Some("date".to_owned()))), 5);
    assert_eq!(weight(&Type::Integer(None)), 1);
    assert_eq!(weight(&Type::Number(Some("é".to_owned()))), 2);
    assert_eq!(
        weight(&Type::Enum(vec![
            Constant::Null,
            Constant::Bool(true),
            Constant::Number("12".to_owned()),
            Constant::String("abc".to_owned()),
        ])),
        10
    );
    assert_eq!(weight(&Type::List(Box::new(string()))), 2);
    assert_eq!(weight(&Type::Map(Box::new(Type::Any))), 2);
    assert_eq!(weight(&Type::Nullable(Box::new(Type::Boolean))), 2);
    assert_eq!(weight(&Type::Tuple(vec![Type::Any, Type::Null])), 3);
    assert_eq!(weight(&named("ab")), 3);
    let documented = Field {
        doc: Some("xyz".to_owned()),
        ..field("ab", Type::Any, true)
    };
    assert_eq!(
        weight(&inline(Shape::Struct(Struct {
            fields: vec![documented],
            rest: Rest::Typed(Box::new(Type::Null)),
        }))),
        9
    );
    for rest in [Rest::Open, Rest::Closed] {
        let empty = Struct {
            fields: Vec::new(),
            rest,
        };
        assert_eq!(weight(&inline(Shape::Struct(empty))), 1);
    }
    let tagged = Tagged {
        tag: "kind".to_owned(),
        variants: vec![
            Variant {
                value: "a".to_owned(),
                doc: Some("d".to_owned()),
                fields: Struct {
                    fields: Vec::new(),
                    rest: Rest::Open,
                },
            },
            Variant {
                value: "bc".to_owned(),
                doc: None,
                fields: Struct {
                    fields: vec![field("x", Type::Any, false)],
                    rest: Rest::Closed,
                },
            },
        ],
    };
    assert_eq!(weight(&inline(Shape::Tagged(tagged))), 14);
    assert_eq!(
        weight(&inline(Shape::Untagged(vec![Type::Any, Type::Null]))),
        3
    );
    assert_eq!(weight(&inline(Shape::Alias(Type::Boolean))), 2);
}

/// A property another schema's stands in the place of is secret where what it
/// stood for holds a secret anywhere, however that names itself.
#[test]
fn what_a_property_stood_for_is_looked_through_once_though_it_holds_itself() {
    let of = |leaf: &str| {
        let text = format!(
            r##"{{"$defs": {{
                "Tree": {{"type": "object", "properties": {{
                    "left": {{"$ref": "#/$defs/Tree"}},
                    "right": {{"$ref": "#/$defs/Tree"}},
                    "leaf": {{"$ref": "#/$defs/{leaf}"}}
                }}}},
                "Key": {{"type": "string", "x-secret": true}},
                "Text": {{"type": "string"}},
                "Own": {{
                    "type": "object",
                    "properties": {{"at": {{"$ref": "#/$defs/Tree"}}}},
                    "oneOf": [
                        {{"properties": {{"at": {{"type": "string"}}, "one": {{}}}}, "required": ["one"]}},
                        {{"properties": {{"two": {{}}}}, "required": ["two"]}}
                    ]
                }}
            }}}}"##
        );
        let schema = Schema::read_marking("", &[("", &text)], Limits::new(), "x-secret").unwrap();
        let model = schema.model().unwrap();
        format!("{:?}", model.definition("Own").unwrap().shape)
    };
    let (text, key) = (of("Text"), of("Key"));
    assert!(text.contains("ty: String(None)"), "{text}");
    assert!(!text.contains("Secret("), "{text}");
    assert!(key.contains("ty: Secret(String(None))"), "{key}");
}
