use lunarlight_schema::{Field, Rest, Schema, Struct};

use super::*;

/// The objects a value of `name` is one of in the schema `text`, in PHP.
fn of(text: &str, name: &str) -> Option<Vec<String>> {
    let model = Schema::read(text).unwrap().model().unwrap();
    let objects = Objects::new(&model, Language::Php);
    let named = named_objects(&model);
    for definition in model.definitions() {
        // What is an object is told alike, whether its names are asked or not.
        let name = definition.name.as_str();
        assert_eq!(
            named.contains(name),
            objects.named(name).is_some(),
            "{name}"
        );
    }
    objects.named(name)
}

/// An object written in place of the fields `fields`, each `required` or
/// not, with the other members `rest` says.
fn object(fields: &[(&str, bool)], rest: Rest) -> Type {
    let fields = fields
        .iter()
        .map(|(name, required)| Field::new((*name).to_owned(), Type::String(None), *required))
        .collect();
    Type::Inline(Box::new(Shape::Struct(Struct::new(fields, rest))))
}

#[test]
fn an_object_is_itself_and_a_union_each_of_its_options() {
    let text = r##"{"$defs": {
        "Pick": {"oneOf": [{"$ref": "#/$defs/Same"}, {"$ref": "#/$defs/Kind"}, {"$ref": "#/$defs/Also"}]},
        "Same": {"$ref": "#/$defs/Note"},
        "Also": {"oneOf": [{"$ref": "#/$defs/Note"}]},
        "Note": {"type": "object", "properties": {"text": {"type": "string"}}},
        "Kind": {"oneOf": [
            {"type": "object", "properties": {"t": {"const": "a"}}, "required": ["t"]},
            {"type": "object", "properties": {"t": {"const": "b"}}, "required": ["t"]}
        ]}
    }}"##;
    // A type reached twice is named once, where it is first reached.
    assert_eq!(
        of(text, "Pick"),
        Some(vec!["Note".to_owned(), "Kind".to_owned()])
    );
    assert_eq!(of(text, "Note"), Some(vec!["Note".to_owned()]));
    assert_eq!(of(text, "Gone"), None);
}

#[test]
fn an_option_written_in_place_is_named_by_its_one_member() {
    let text = r##"{"$defs": {
        "Pick": {"oneOf": [
            {"type": "object", "properties": {"line-height": {"type": "number"}}, "required": ["line-height"]},
            {"$ref": "#/$defs/Note"}
        ]},
        "Note": {"type": "object", "properties": {"text": {"type": "string"}}}
    }}"##;
    let names = Some(vec!["PickLineHeight".to_owned(), "Note".to_owned()]);
    assert_eq!(of(text, "Pick"), names);
}

#[test]
fn a_value_that_may_be_something_else_is_one_of_no_objects() {
    let one = |key: &str| {
        format!(
            r#"{{"type": "object", "properties": {{"{key}": {{"type": "string"}}}}, "required": ["{key}"]}}"#
        )
    };
    let twice = format!(
        r#"{{"$defs": {{"Pick": {{"oneOf": [{}, {}]}}}}}}"#,
        one("a"),
        one("a")
    );
    assert_eq!(of(&twice, "Pick"), None);
    let text = format!(
        r##"{{"$defs": {{
            "Worded": {{"oneOf": [{}, {{"type": "string"}}]}},
            "Listed": {{"oneOf": [{{"$ref": "#/$defs/Note"}}, {{"type": "array", "items": {{"$ref": "#/$defs/Note"}}}}]}},
            "Inner": {{"oneOf": [{{"$ref": "#/$defs/Worded"}}]}},
            "Text": {{"type": "string"}},
            "Words": {{"enum": ["a", "b"]}},
            "Note": {{"type": "object", "properties": {{"text": {{"type": "string"}}}}}}
        }}}}"##,
        one("a")
    );
    for name in ["Worded", "Listed", "Inner", "Text", "Words"] {
        assert_eq!(of(&text, name), None, "{name}");
    }
}

#[test]
fn only_options_in_place_that_are_each_an_object_of_one_member_are_known_by_it() {
    let named = Type::Named("Note".to_owned());
    let one = object(&[("a", true)], Rest::Closed);
    let other = object(&[("b", true)], Rest::Open);
    let options = [named.clone(), one.clone(), other.clone()];
    assert_eq!(keyed(&options), Some(vec![None, Some("a"), Some("b")]));
    // Each but the last is refused for itself, so none has a member named as
    // the one beside it.
    let refused = [
        object(&[("c", false)], Rest::Closed),
        object(&[("c", true), ("d", true)], Rest::Closed),
        object(&[("c", true)], Rest::Typed(Box::new(Type::Any))),
        Type::Inline(Box::new(Shape::Alias(Type::Any))),
        Type::Nullable(Box::new(other.clone())),
        one.clone(),
    ];
    for option in refused {
        assert_eq!(keyed(&[one.clone(), option.clone()]), None, "{option:?}");
    }
    // A type that may be null beside one written in place is no option of
    // its own written in place.
    let options = [Type::Nullable(Box::new(named)), other];
    assert_eq!(keyed(&options), Some(vec![None, Some("b")]));
}

#[test]
fn each_type_is_written_by_its_own_name_or_one_made_of_its_words() {
    let text = r#"{"$defs": {
        "body-setup": {"type": "object", "properties": {"house": {"type": "string"}}},
        "Panel_of_Mark": {"type": "string"},
        "BodySetup": {"type": "integer"}
    }}"#;
    let model = Schema::read(text).unwrap().model().unwrap();
    let written: Vec<(String, String)> = names(&model, Language::Python).into_iter().collect();
    let pair = |name: &str, written: &str| (name.to_owned(), written.to_owned());
    assert_eq!(
        written,
        [
            pair("BodySetup", "BodySetup"),
            pair("Panel_of_Mark", "Panel_of_Mark"),
            pair("body-setup", "BodySetup2"),
        ]
    );
}

#[test]
fn an_option_that_is_no_object_leads_nowhere_and_the_objects_show_their_number() {
    let text = r##"{"$defs": {
        "One": {"oneOf": [{"$ref": "#/$defs/Note"}]},
        "Note": {"type": "object", "properties": {"text": {"type": "string"}}}
    }}"##;
    let mut options = vec![Type::Named("Note".to_owned())];
    assert_eq!(leads(&Shape::Untagged(options.clone())), Some(vec!["Note"]));
    options.push(Type::Any);
    assert_eq!(leads(&Shape::Untagged(options)), None);
    let model = Schema::read(text).unwrap().model().unwrap();
    let shown = format!("{:?}", Objects::new(&model, Language::Php));
    assert_eq!(shown, "Objects { types: 2, .. }");
}

/// A named object whose schema marks it is written in place, under a name of
/// its own, and is the one object it was.
#[test]
fn an_object_marked_a_secret_is_one_and_a_text_marked_so_is_none() {
    let text = r##"{"$defs": {
        "Login": {"type": "object", "x-secret": true, "properties": {"word": {"type": "string"}}},
        "Key": {"type": "string", "x-secret": true},
        "Either": {"oneOf": [{"$ref": "#/$defs/Login"}]}
    }}"##;
    let limits = lunarlight_schema::Limits::new();
    let schema = Schema::read_marking("", &[("", text)], limits, "x-secret").unwrap();
    let model = schema.model().unwrap();
    assert!(named_objects(&model).into_iter().eq(["Either", "Login"]));
    let objects = Objects::new(&model, Language::Php);
    let login = objects.named("Login").unwrap();
    assert_eq!(login.len(), 1, "{login:?}");
    assert_eq!(objects.named("Either"), Some(login));
    assert_eq!(objects.named("Key"), None);
}
