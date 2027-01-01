use super::*;
use crate::Schema;

/// The model of one schema.
fn model(schema: &str) -> Model {
    Schema::read(schema).unwrap().model().unwrap()
}

/// Each change from `before` to `after`, as a vector writes it.
fn changes(before: &str, after: &str) -> Vec<(String, &'static str, bool, bool)> {
    compare(&model(before), &model(after))
        .into_iter()
        .map(|change| {
            (
                change.at,
                change.what.name(),
                change.breaks_reader,
                change.breaks_writer,
            )
        })
        .collect()
}

/// What `changes` finds where nothing changed.
fn unchanged() -> Vec<(String, &'static str, bool, bool)> {
    Vec::new()
}

fn one(
    at: &str,
    what: &'static str,
    reader: bool,
    writer: bool,
) -> (String, &'static str, bool, bool) {
    (at.to_owned(), what, reader, writer)
}

/// A schema with one type, `Report`, of one field.
fn report(field: &str, schema: &str, required: bool) -> String {
    let required = if required {
        format!(r#""{field}""#)
    } else {
        String::new()
    };
    format!(
        r##"{{"$defs": {{"Report": {{"type": "object", "properties": {{"{field}": {schema}}}, "required": [{required}]}}}}, "$ref": "#/$defs/Report"}}"##
    )
}

/// [`report`], beside a type `Set` of `schema`.
fn beside_a_set(field: &str, schema: &str, set: &str) -> String {
    format!(
        r##"{{"$defs": {{"Set": {set}, "Report": {{"type": "object", "properties": {{"{field}": {schema}}}, "required": ["{field}"]}}}}, "$ref": "#/$defs/Report"}}"##
    )
}

#[test]
fn two_models_that_agree_change_nothing() {
    let schema = report("binary", r#"{"type": "string"}"#, true);
    assert_eq!(changes(&schema, &schema), unchanged());
}

#[test]
fn what_a_value_means_is_not_compared() {
    // Rewording a description moves the contract's words and nothing a
    // client codes against.
    let before = report("binary", r#"{"type": "string"}"#, true);
    let after = report(
        "binary",
        r#"{"type": "string", "description": "At length.", "title": "T", "default": "x", "examples": ["y"], "minLength": 1}"#,
        true,
    );
    assert_eq!(changes(&before, &after), unchanged());
}

#[test]
fn a_nullable_value_or_a_union_reads_the_same_whichever_order_it_is_written_in() {
    assert_eq!(
        changes(
            r#"{"type": ["string", "null"]}"#,
            r#"{"type": ["null", "string"]}"#
        ),
        unchanged()
    );
    assert_eq!(
        changes(
            r##"{"oneOf": [{"type": "null"}, {"$ref": "#/$defs/Plan"}], "$defs": {"Plan": {}}}"##,
            r##"{"oneOf": [{"$ref": "#/$defs/Plan"}, {"type": "null"}], "$defs": {"Plan": {}}}"##
        ),
        unchanged()
    );
}

#[test]
fn a_field_added_breaks_a_writer_only_where_it_is_required() {
    let before = report("binary", r#"{"type": "string"}"#, true);
    let optional = r##"{"$defs": {"Report": {"type": "object", "properties": {"binary": {"type": "string"}, "stack": {}}, "required": ["binary"]}}, "$ref": "#/$defs/Report"}"##;
    assert_eq!(
        changes(&before, optional),
        [one("Report.stack", "added", false, false)]
    );
    let required = r##"{"$defs": {"Report": {"type": "object", "properties": {"binary": {"type": "string"}, "stack": {}}, "required": ["binary", "stack"]}}, "$ref": "#/$defs/Report"}"##;
    assert_eq!(
        changes(&before, required),
        [one("Report.stack", "added", false, true)]
    );
}

#[test]
fn a_field_that_is_gone_is_named() {
    let before = report("binary", r#"{"type": "string"}"#, true);
    let after = report("stack", r#"{"type": "string"}"#, true);
    assert_eq!(
        changes(&before, &after),
        [
            one("Report.binary", "removed", true, false),
            one("Report.stack", "added", false, true),
        ]
    );
}

#[test]
fn a_field_gone_from_a_closed_object_breaks_its_writers_too() {
    let before =
        r#"{"type": "object", "properties": {"a": {}, "b": {}}, "additionalProperties": false}"#;
    let after = r#"{"type": "object", "properties": {"a": {}}, "additionalProperties": false}"#;
    assert_eq!(changes(before, after), [one("#.b", "removed", true, true)]);
}

#[test]
fn a_field_gone_under_typed_members_breaks_its_writers_unless_they_take_anything() {
    let with = |properties: &str, rest: &str| {
        format!(
            r#"{{"type": "object", "properties": {{{properties}}}, "additionalProperties": {rest}}}"#
        )
    };
    let typed = |properties: &str| with(properties, r#"{"type": "string"}"#);
    assert_eq!(
        changes(&typed(r#""a": {}, "b": {}"#), &typed(r#""a": {}"#)),
        [one("#.b", "removed", true, true)]
    );
    let any = |properties: &str| with(properties, "{}");
    assert_eq!(
        changes(&any(r#""a": {}, "b": {}"#), &any(r#""a": {}"#)),
        [one("#.b", "removed", true, false)]
    );
}

#[test]
fn a_field_that_changed_type_is_retyped() {
    let before = report(
        "supported",
        r#"{"type": "array", "items": {"type": "integer", "format": "uint32"}}"#,
        true,
    );
    let after = report("supported", r#"{"type": "string"}"#, true);
    assert_eq!(
        changes(&before, &after),
        [one("Report.supported", "retyped", true, true)]
    );
    let after = report(
        "supported",
        r#"{"type": "array", "items": {"type": "integer", "format": "uint64"}}"#,
        true,
    );
    assert_eq!(
        changes(&before, &after),
        [one("Report.supported[]", "retyped", true, true)]
    );
}

#[test]
fn a_field_that_may_now_be_left_out_breaks_its_readers() {
    let required = report("binary", r#"{"type": "string"}"#, true);
    let optional = report("binary", r#"{"type": "string"}"#, false);
    assert_eq!(
        changes(&required, &optional),
        [one("Report.binary", "now_optional", true, false)]
    );
    // And the other way round breaks a writer, which never sent it.
    assert_eq!(
        changes(&optional, &required),
        [one("Report.binary", "now_required", false, true)]
    );
}

#[test]
fn a_value_that_may_now_be_null_breaks_its_readers() {
    let before = report("binary", r#"{"type": "string"}"#, true);
    let after = report("binary", r#"{"type": ["string", "null"]}"#, true);
    assert_eq!(
        changes(&before, &after),
        [one("Report.binary", "now_nullable", true, false)]
    );
    assert_eq!(
        changes(&after, &before),
        [one("Report.binary", "no_longer_nullable", false, true)]
    );
    let retyped = report("binary", r#"{"type": ["integer", "null"]}"#, true);
    assert_eq!(
        changes(&before, &retyped),
        [
            one("Report.binary", "now_nullable", true, false),
            one("Report.binary", "retyped", true, true),
        ]
    );
    assert_eq!(
        changes(&after, &retyped),
        [one("Report.binary", "retyped", true, true)]
    );
}

#[test]
fn a_type_that_is_gone_is_named_rather_than_its_fields_one_by_one() {
    let before = report("binary", r#"{"type": "string"}"#, true);
    assert_eq!(
        changes(&before, r#"{"type": "string"}"#),
        [
            one("Report", "removed", true, true),
            one("#", "retyped", true, true),
        ]
    );
    assert_eq!(
        changes(r#"{"type": "string"}"#, &before),
        [
            one("Report", "added", false, false),
            one("#", "retyped", true, true),
        ]
    );
}

/// A bare string that comes to name a closed set of strings still delivers
/// a string, so nothing a reader parses fails; a writer may be sending a
/// string the set does not hold.
#[test]
fn a_string_that_becomes_a_closed_set_of_strings_is_narrowed() {
    let before = beside_a_set("reversal", r#"{"type": "string"}"#, r#"{"enum": ["x"]}"#);
    let after = beside_a_set(
        "reversal",
        r##"{"$ref": "#/$defs/Set"}"##,
        r#"{"oneOf": [{"const": "x"}]}"#,
    );
    assert_eq!(
        changes(&before, &after),
        [one("Report.reversal", "narrowed", false, true)]
    );
    assert_eq!(
        changes(&after, &before),
        [one("Report.reversal", "widened", true, false)]
    );
    let inline = beside_a_set(
        "reversal",
        r#"{"enum": ["whole", "none"]}"#,
        r#"{"enum": ["x"]}"#,
    );
    assert_eq!(
        changes(&before, &inline),
        [one("Report.reversal", "narrowed", false, true)]
    );
}

/// A reference is otherwise compared by the name it names: a string that
/// comes to name a set with anything but strings in it, or a type that is
/// no set at all, changed what arrives.
#[test]
fn a_string_that_becomes_anything_else_by_reference_is_retyped() {
    let before = beside_a_set("reversal", r#"{"type": "string"}"#, r#"{"enum": ["x"]}"#);
    for after in [
        beside_a_set(
            "reversal",
            r##"{"$ref": "#/$defs/Set"}"##,
            r#"{"enum": ["x", 1]}"#,
        ),
        beside_a_set(
            "reversal",
            r##"{"$ref": "#/$defs/Set"}"##,
            r#"{"type": "object"}"#,
        ),
    ] {
        let found: Vec<_> = changes(&before, &after)
            .into_iter()
            .filter(|change| change.0 == "Report.reversal")
            .collect();
        assert_eq!(
            found,
            [one("Report.reversal", "retyped", true, true)],
            "{after}"
        );
    }
}

/// Only a bare string narrows: a number does not become one by naming a set
/// of strings.
#[test]
fn only_a_string_is_narrowed_to_a_set_of_strings() {
    let before = beside_a_set("reversal", r#"{"type": "integer"}"#, r#"{"enum": ["x"]}"#);
    let after = beside_a_set(
        "reversal",
        r##"{"$ref": "#/$defs/Set"}"##,
        r#"{"enum": ["x"]}"#,
    );
    assert_eq!(
        changes(&before, &after),
        [one("Report.reversal", "retyped", true, true)]
    );
}

#[test]
fn a_value_taken_out_of_a_set_breaks_both_and_one_added_neither() {
    let before = beside_a_set(
        "reversal",
        r#"{"type": "string"}"#,
        r#"{"enum": ["whole", "none"]}"#,
    );
    let after = beside_a_set(
        "reversal",
        r#"{"type": "string"}"#,
        r#"{"enum": ["whole"]}"#,
    );
    assert_eq!(
        changes(&before, &after),
        [one("Set = \"none\"", "value_removed", true, true)]
    );
    assert_eq!(
        changes(&after, &before),
        [one("Set = \"none\"", "value_added", false, false)]
    );
    assert_eq!(
        changes(r#"{"enum": [1, 2.0]}"#, r#"{"enum": [2, 1.0, null]}"#),
        [one("# = null", "value_added", false, false)]
    );
}

#[test]
fn a_whole_number_that_becomes_any_number_is_widened() {
    assert_eq!(
        changes(r#"{"type": "integer"}"#, r#"{"type": "number"}"#),
        [one("#", "widened", true, false)]
    );
    assert_eq!(
        changes(r#"{"type": "number"}"#, r#"{"type": "integer"}"#),
        [one("#", "narrowed", false, true)]
    );
}

#[test]
fn a_variant_taken_out_breaks_both_and_one_added_neither() {
    let variant = |value: &str| {
        format!(r#"{{"properties": {{"kind": {{"const": "{value}"}}}}, "required": ["kind"]}}"#)
    };
    let before = format!(r#"{{"oneOf": [{}, {}]}}"#, variant("a"), variant("b"));
    let after = format!(r#"{{"oneOf": [{}, {}]}}"#, variant("a"), variant("c"));
    assert_eq!(
        changes(&before, &after),
        [
            one("#(b)", "removed", true, true),
            one("#(c)", "added", false, false),
        ]
    );
    let changed = format!(
        r#"{{"oneOf": [{}, {{"properties": {{"kind": {{"const": "b"}}, "n": {{}}}}, "required": ["kind", "n"]}}]}}"#,
        variant("a")
    );
    assert_eq!(
        changes(&before, &changed),
        [one("#(b).n", "added", false, true)]
    );
}

#[test]
fn an_untagged_union_is_compared_option_by_option() {
    assert_eq!(
        changes(
            r#"{"oneOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]}"#,
            r#"{"oneOf": [{"type": "string"}, {"type": "array", "items": {"type": "boolean"}}]}"#
        ),
        [one("#|1[]", "retyped", true, true)]
    );
    assert_eq!(
        changes(
            r#"{"oneOf": [{"type": "string"}, {"type": "boolean"}]}"#,
            r#"{"oneOf": [{"type": "string"}, {"type": "boolean"}, {"type": "integer"}]}"#
        ),
        [one("#", "retyped", true, true)]
    );
}

/// An object of the one member `key`, as a union's option.
fn keyed(key: &str, schema: &str) -> String {
    format!(r#"{{"properties": {{"{key}": {schema}}}, "required": ["{key}"]}}"#)
}

fn union(options: &[&str]) -> String {
    format!(r#"{{"oneOf": [{}]}}"#, options.join(", "))
}

#[test]
fn an_untagged_union_of_options_with_keys_is_compared_by_them() {
    let string = r#"{"type": "string"}"#;
    let (a, b) = (keyed("a", string), keyed("b", string));
    let c = keyed("c", r#"{"type": "integer"}"#);
    let before = union(&[&a, &b]);
    assert_eq!(
        changes(&before, &union(&[&c, &b, &a])),
        [one("#|c", "added", false, false)]
    );
    assert_eq!(
        changes(&before, &union(&[&b, &c])),
        [
            one("#|a", "removed", true, true),
            one("#|c", "added", false, false),
        ]
    );
    // As many options, in another order, are compared by their keys too.
    let retyped = keyed("a", r#"{"type": "integer"}"#);
    assert_eq!(
        changes(&before, &union(&[&b, &retyped])),
        [one("#|a.a", "retyped", true, true)]
    );
    // A closed object has its key as an open one has.
    let closed = r#"{"properties": {"c": {}}, "required": ["c"], "additionalProperties": false}"#;
    assert_eq!(
        changes(&before, &union(&[&a, &b, closed])),
        [one("#|c", "added", false, false)]
    );
}

#[test]
fn a_string_an_option_is_is_a_key_of_it() {
    let a = keyed("a", "{}");
    let words = |words: &str| format!(r#"{{"enum": [{words}]}}"#);
    let before = union(&[&words(r#""x", "y""#), &a]);
    assert_eq!(
        changes(&before, &union(&[&a, &words(r#""y""#), &words(r#""z""#)])),
        [
            one(r#"# = "x""#, "value_removed", true, true),
            one(r#"# = "z""#, "value_added", false, false),
        ]
    );
}

#[test]
fn a_union_of_one_option_may_gain_another() {
    let a = keyed("a", "{}");
    let b = keyed("b", "{}");
    let words = r#"{"enum": ["x"]}"#;
    for (before, after, change) in [
        (&a, union(&[&a, &b]), one("#|b", "added", false, false)),
        (
            &union(&[&a, &b]),
            a.clone(),
            one("#|b", "removed", true, true),
        ),
        (
            &words.to_owned(),
            union(&[words, &a]),
            one("#|a", "added", false, false),
        ),
        (
            &union(&[words, &a]),
            words.to_owned(),
            one("#|a", "removed", true, true),
        ),
    ] {
        assert_eq!(changes(before, &after), [change], "{before} {after}");
    }
    // One is no union of either.
    for (before, after) in [(a.as_str(), words), (words, a.as_str())] {
        assert_eq!(changes(before, after), [one("#", "retyped", true, true)]);
    }
    let named = |schema: &str| format!(r##"{{"$defs": {{"A": {schema}}}, "$ref": "#/$defs/A"}}"##);
    assert_eq!(
        changes(&named(&a), &named(&union(&[&a, &b]))),
        [one("A|b", "added", false, false)]
    );
    assert_eq!(
        changes(&named(words), &named(&union(&[words, &a]))),
        [one("A|a", "added", false, false)]
    );
}

#[test]
fn a_named_option_has_the_key_of_its_type_and_is_compared_by_its_name() {
    let schema = |x: &str, options: &str| {
        format!(
            r##"{{"$defs": {{
                "A": {{"properties": {{"a": {{"type": "{x}"}}}}, "required": ["a"]}},
                "B": {{"$ref": "#/$defs/A"}},
                "W": {{"enum": ["{x}", "w"]}}
            }}, "oneOf": [{options}]}}"##
        )
    };
    let (a, w) = (r##"{"$ref": "#/$defs/A"}"##, r##"{"$ref": "#/$defs/W"}"##);
    let c = keyed("c", "{}");
    // What A and W hold is said of them, and not of the union again.
    assert_eq!(
        changes(
            &schema("string", &format!("{a}, {w}")),
            &schema("integer", &format!("{w}, {c}, {a}"))
        ),
        [
            one("A.a", "retyped", true, true),
            one(r#"W = "string""#, "value_removed", true, true),
            one(r#"W = "integer""#, "value_added", false, false),
            one("#|c", "added", false, false),
        ]
    );
    // An option that names another type is retyped, whatever both hold.
    let b = r##"{"$ref": "#/$defs/B"}"##;
    assert_eq!(
        changes(
            &schema("string", &format!("{a}, {w}")),
            &schema("string", &format!("{b}, {w}"))
        ),
        [one("#|a", "retyped", true, true)]
    );
}

#[test]
fn a_union_with_an_option_that_has_no_key_of_its_own_is_compared_by_place() {
    let a = keyed("a", r#"{"type": "string"}"#);
    for option in [
        // No object, and no closed set of strings.
        r#"{"type": "string"}"#,
        r#"{"enum": [1]}"#,
        r#"{"additionalProperties": {"type": "string"}}"#,
        // No one member that is always there.
        r#"{"properties": {"b": {}}}"#,
        r#"{"properties": {"b": {}, "c": {}}, "required": ["b", "c"]}"#,
        r#"{"properties": {"b": {}}, "required": ["b"], "additionalProperties": {"type": "string"}}"#,
        // The key of the other option.
        r#"{"properties": {"a": {"type": "boolean"}}, "required": ["a"]}"#,
        r#"{"enum": ["a"]}"#,
    ] {
        let (two, three) = (
            union(&[&a, option]),
            union(&[&a, option, r#"{"enum": ["x"]}"#]),
        );
        for (before, after) in [(&two, &three), (&three, &two), (&a, &two), (&two, &a)] {
            assert_eq!(
                changes(before, after),
                [one("#", "retyped", true, true)],
                "{before} {after}"
            );
        }
    }
    // A tagged union is told apart by its tag, which is no option's key.
    let tagged = r#"{"oneOf": [
        {"properties": {"kind": {"const": "a"}}, "required": ["kind"]},
        {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}
    ]}"#;
    let keys = union(&[&a, &keyed("b", "{}")]);
    for (before, after) in [(tagged, keys.as_str()), (&keys, tagged)] {
        assert_eq!(changes(before, after), [one("#", "retyped", true, true)]);
    }
}

#[test]
fn maps_and_tuples_are_compared_by_what_they_hold() {
    assert_eq!(
        changes(
            r#"{"additionalProperties": {"type": "string"}}"#,
            r#"{"additionalProperties": {"type": "integer"}}"#
        ),
        [one("#{}", "retyped", true, true)]
    );
    assert_eq!(
        changes(
            r#"{"prefixItems": [{"type": "string"}, {"type": "string"}], "items": false}"#,
            r#"{"prefixItems": [{"type": "string"}, {"type": ["string", "null"]}], "items": false}"#
        ),
        [one("#[1]", "now_nullable", true, false)]
    );
    assert_eq!(
        changes(
            r#"{"prefixItems": [{}], "items": false}"#,
            r#"{"prefixItems": [{}, {}], "items": false}"#
        ),
        [one("#", "retyped", true, true)]
    );
}

#[test]
fn the_members_beside_a_struct_s_fields_may_be_closed_opened_or_typed() {
    let struct_with =
        |rest: &str| format!(r#"{{"properties": {{"a": {{}}}}, "additionalProperties": {rest}}}"#);
    let open = struct_with("true");
    let closed = struct_with("false");
    let typed = struct_with(r#"{"type": "string"}"#);
    let retyped = struct_with(r#"{"type": "integer"}"#);
    assert_eq!(changes(&open, &closed), [one("#", "closed", false, true)]);
    assert_eq!(changes(&closed, &open), [one("#", "opened", false, false)]);
    assert_eq!(changes(&typed, &closed), [one("#", "closed", false, true)]);
    assert_eq!(changes(&closed, &typed), [one("#", "opened", false, false)]);
    assert_eq!(changes(&open, &typed), [one("#", "narrowed", false, true)]);
    assert_eq!(changes(&typed, &open), [one("#", "widened", true, false)]);
    assert_eq!(
        changes(&typed, &retyped),
        [one("#{}", "retyped", true, true)]
    );
}

#[test]
fn a_struct_that_becomes_a_union_is_retyped() {
    assert_eq!(
        changes(
            r#"{"properties": {"a": {}}}"#,
            r#"{"oneOf": [{"type": "string"}, {"type": "integer"}]}"#
        ),
        [one("#", "retyped", true, true)]
    );
}

#[test]
fn a_type_is_compared_once_by_its_name() {
    let before = r##"{"$defs": {"A": {"type": "string"}}, "properties": {"x": {"$ref": "#/$defs/A"}, "y": {"$ref": "#/$defs/A"}}}"##;
    let after = r##"{"$defs": {"A": {"type": "integer"}}, "properties": {"x": {"$ref": "#/$defs/A"}, "y": {"$ref": "#/$defs/A"}}}"##;
    assert_eq!(changes(before, after), [one("A", "retyped", true, true)]);
}

#[test]
fn each_kind_of_change_has_its_name() {
    let all = [
        (What::Added, "added"),
        (What::Removed, "removed"),
        (What::Retyped, "retyped"),
        (What::Narrowed, "narrowed"),
        (What::Widened, "widened"),
        (What::NowOptional, "now_optional"),
        (What::NowRequired, "now_required"),
        (What::NowNullable, "now_nullable"),
        (What::NoLongerNullable, "no_longer_nullable"),
        (What::ValueAdded, "value_added"),
        (What::ValueRemoved, "value_removed"),
        (What::Opened, "opened"),
        (What::Closed, "closed"),
    ];
    for (what, name) in all {
        assert_eq!(what.name(), name);
    }
    assert_eq!(written(&Constant::Null), "null");
    assert_eq!(written(&Constant::Bool(false)), "false");
    assert_eq!(written(&Constant::Number("1.50".to_owned())), "1.50");
    assert_eq!(written(&Constant::String("a\"b".to_owned())), r#""a\"b""#);
    assert!(same(
        &Constant::Number("1".to_owned()),
        &Constant::Number("1.0".to_owned())
    ));
    assert!(!same(
        &Constant::Number("1".to_owned()),
        &Constant::String("1".to_owned())
    ));
    // A number no digit is read from is one only with what is written alike.
    let unread = Constant::Number("-".to_owned());
    assert!(same(&unread, &unread.clone()));
    assert!(!same(&unread, &Constant::Number("1".to_owned())));
}

/// A model of `schema`, whose secrets `x-secret` marks.
fn marked(schema: &str) -> Model {
    crate::Schema::read_marking("", &[("", schema)], crate::Limits::new(), "x-secret")
        .unwrap()
        .model()
        .unwrap()
}

#[test]
fn who_may_see_a_value_is_no_change_of_what_it_is() {
    let of = |mark: &str| {
        marked(&format!(
            r##"{{"$defs": {{
                "Token": {{"type": "string"{mark}}},
                "Login": {{"type": "object", "properties": {{"user": {{"type": "string"}}}}{mark}}},
                "App": {{"type": "object", "properties": {{
                    "keys": {{"type": "array", "items": {{"type": "string"{mark}}}}},
                    "kind": {{"type": ["string", "null"]{mark}}}
                }}, "additionalProperties": {{"type": "integer"{mark}}}}}
            }}}}"##
        ))
    };
    let (plain, secret) = (of(""), of(r#", "x-secret": true"#));
    assert_eq!(compare(&plain, &secret), []);
    assert_eq!(compare(&secret, &plain), []);
}

#[test]
fn members_of_any_value_are_the_same_whether_or_not_each_is_a_secret() {
    let of = |mark: &str, rest: &str| {
        marked(&format!(
            r#"{{"oneOf": [{{"type": "object", "properties": {{"kind": {{"const": "a"}}}}, "required": ["kind"]{mark}{rest}}}]}}"#
        ))
    };
    let mark = r#", "x-secret": true"#;
    let (open, secret) = (of("", ""), of(mark, ""));
    assert_ne!(open, secret);
    assert_eq!(compare(&open, &secret), []);
    assert_eq!(compare(&secret, &open), []);
    // One of a type is not any, marked or not.
    let typed = of(mark, r#", "additionalProperties": {"type": "string"}"#);
    assert_ne!(compare(&open, &typed), []);
    assert_ne!(compare(&typed, &open), []);
    let plain = of("", r#", "additionalProperties": {"type": "string"}"#);
    assert_ne!(compare(&open, &plain), []);
}

#[test]
fn an_option_marked_a_secret_keeps_the_key_it_is_told_apart_by() {
    let option = |key: &str, mark: &str| {
        format!(r#"{{"properties": {{"{key}": {{}}}}, "required": ["{key}"]{mark}}}"#)
    };
    let union = |options: &[String]| marked(&format!(r#"{{"oneOf": [{}]}}"#, options.join(", ")));
    let mark = r#", "x-secret": true"#;
    let before = union(&[option("a", ""), option("b", "")]);
    let after = union(&[option("c", mark), option("b", ""), option("a", mark)]);
    let changes = compare(&before, &after);
    let told = changes
        .iter()
        .map(|change| (change.at.as_str(), change.what.name()));
    assert_eq!(told.collect::<Vec<_>>(), [("#|c", "added")]);
}

#[test]
fn what_a_secret_is_changes_as_any_value_does() {
    let of = |ty: &str| {
        marked(&format!(
            r#"{{"properties": {{"a": {{{ty}, "x-secret": true}}}}, "additionalProperties": {{"x-secret": true}}}}"#
        ))
    };
    let told = |before: &str, after: &str| {
        let changes = compare(&of(before), &of(after));
        let told = changes.iter().map(|change| change.what.name());
        told.collect::<Vec<_>>()
    };
    let (string, words) = (r#""type": "string""#, r#""enum": ["x"]"#);
    assert_eq!(told(string, words), ["narrowed"]);
    assert_eq!(told(words, string), ["widened"]);
    // A field gone is held to what the other members may be, which is any.
    let gone = marked(r#"{"properties": {"b": {}}, "additionalProperties": {"x-secret": true}}"#);
    let changes = compare(&of(string), &gone);
    assert_eq!(
        changes.first().map(|change| change.breaks_writer),
        Some(false)
    );
    // By the name of an alias of a set.
    let named = |shape: &str| {
        marked(&format!(
            r##"{{"$defs": {{"Set": {{"enum": ["x"], "x-secret": true}}}}, "properties": {{"a": {shape}}}}}"##
        ))
    };
    let changes = compare(
        &named(r#"{"type": "string"}"#),
        &named(r##"{"$ref": "#/$defs/Set"}"##),
    );
    let told: Vec<&str> = changes.iter().map(|change| change.what.name()).collect();
    assert_eq!(told, ["narrowed"]);
}
