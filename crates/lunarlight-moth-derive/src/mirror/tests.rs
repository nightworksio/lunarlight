use super::*;
use crate::testing::{one, refusal};

/// The struct `source` is.
fn item(source: &str) -> syn::ItemStruct {
    syn::parse_str(source).expect("the source is a struct")
}

/// The name serde gives the one field of the struct `source`.
fn named(source: &str) -> syn::Result<String> {
    let item = item(source);
    let container = Container::read(&item.attrs)?;
    let field = item.fields.iter().next().expect("the struct has a field");
    let ident = field.ident.as_ref().expect("the field has a name");
    Field::read(&field.attrs)?.name(ident, &container)
}

#[test]
fn each_rule_writes_a_field_s_name_as_serde_does() {
    let field = "first_seen_at";
    let written: Vec<(&str, String)> = RULES
        .iter()
        .map(|(name, rule)| (*name, rule.apply(field)))
        .collect();
    assert_eq!(
        written,
        [
            ("lowercase", "first_seen_at".to_owned()),
            ("UPPERCASE", "FIRST_SEEN_AT".to_owned()),
            ("PascalCase", "FirstSeenAt".to_owned()),
            ("camelCase", "firstSeenAt".to_owned()),
            ("snake_case", "first_seen_at".to_owned()),
            ("SCREAMING_SNAKE_CASE", "FIRST_SEEN_AT".to_owned()),
            ("kebab-case", "first-seen-at".to_owned()),
            ("SCREAMING-KEBAB-CASE", "FIRST-SEEN-AT".to_owned()),
        ]
    );
    assert_eq!(Rule::Camel.apply(""), "");
    assert_eq!(Rule::Pascal.apply("a__b"), "AB");
}

#[test]
fn a_field_is_named_by_its_rename_or_its_struct_s_rule() {
    let cases = [
        ("struct A { first_seen: u8 }", "first_seen"),
        ("struct A { r#type: u8 }", "type"),
        (
            r#"#[serde(rename_all = "camelCase")] struct A { first_seen: u8 }"#,
            "firstSeen",
        ),
        (
            r#"#[serde(rename_all = "camelCase")] struct A { #[serde(rename = "seen")] first_seen: u8 }"#,
            "seen",
        ),
        (
            r#"#[serde(rename_all(serialize = "kebab-case", deserialize = "kebab-case"))] struct A { first_seen: u8 }"#,
            "first-seen",
        ),
        (
            r#"struct A { #[serde(rename(serialize = "s", deserialize = "s"))] first_seen: u8 }"#,
            "s",
        ),
        (
            r#"#[serde(deny_unknown_fields, rename = "B", crate = "serde", bound = "", expecting = "a")] struct A { #[serde(alias = "x", borrow, bound(serialize = ""))] f: u8 }"#,
            "f",
        ),
    ];
    for (source, name) in cases {
        assert_eq!(named(source).unwrap(), name, "{source}");
    }
}

#[test]
fn a_field_written_by_one_name_and_read_by_another_is_refused() {
    let says = |written: &str, read: &str| {
        format!(
            "serde writes `first_seen` as \"{written}\" and reads it as \"{read}\", and a schema names a member once: write `impl Typed` by hand"
        )
    };
    assert_eq!(
        refusal(named(
            r#"struct A { #[serde(rename(deserialize = "seen"))] first_seen: u8 }"#
        )),
        one(&says("first_seen", "seen"), "\"seen\"")
    );
    assert_eq!(
        refusal(named(
            r#"struct A { #[serde(rename(serialize = "seen"))] first_seen: u8 }"#
        )),
        one(&says("seen", "first_seen"), "\"seen\"")
    );
    assert_eq!(
        refusal(named(
            r#"#[serde(rename_all(serialize = "camelCase"))] struct A { first_seen: u8 }"#
        )),
        one(&says("firstSeen", "first_seen"), "first_seen")
    );
}

#[test]
fn what_says_whether_a_member_may_be_left_out_is_read() {
    let field = |source: &str| {
        let item = item(source);
        let field = item.fields.iter().next().expect("a field");
        Field::read(&field.attrs).unwrap()
    };
    let read = field(r#"struct A { #[serde(default)] #[serde(skip_serializing_if = "x")] a: u8 }"#);
    assert!(read.default && read.left_out && read.skipped.is_none());
    let read = field(r#"struct A { #[serde(default = "zero", skip)] a: u8 }"#);
    assert!(read.default && !read.left_out && read.skipped.is_some());
    let bare = field("struct A { a: u8 }");
    assert!(!bare.default && !bare.left_out && bare.skipped.is_none());
    let container = |source: &str| Container::read(&item(source).attrs).unwrap().default;
    assert!(container("#[serde(default)] struct A { a: u8 }"));
    assert!(container(
        r#"#[serde(default = "make")] struct A { a: u8 }"#
    ));
    assert!(!container("struct A { a: u8 }"));
}

#[test]
fn a_word_that_shapes_the_body_otherwise_is_refused() {
    let says = |word: &str| {
        format!(
            "`#[serde({word})]` shapes the body in a way `Typed` does not say: write `impl Typed` by hand"
        )
    };
    for (word, written) in [
        ("tag", r#"tag = "type""#),
        ("transparent", "transparent"),
        ("untagged", "untagged"),
        ("from", r#"from = "B""#),
    ] {
        let source = format!("#[serde({written})] struct A {{ a: u8 }}");
        let read = Container::read(&item(&source).attrs).map(|_| ());
        assert_eq!(refusal(read), one(&says(word), word), "{source}");
    }
    for (word, written) in [
        ("flatten", "flatten"),
        ("with", r#"with = "m""#),
        ("skip_serializing", "skip_serializing"),
        ("skip_deserializing", "skip_deserializing"),
        ("deserialize_with", r#"deserialize_with = "f""#),
    ] {
        let source = format!("struct A {{ #[serde({written})] a: u8 }}");
        assert_eq!(refusal(named(&source)), one(&says(word), word), "{source}");
    }
}

#[test]
fn a_rule_serde_does_not_name_and_a_side_it_does_not_take_are_refused() {
    let source = r#"#[serde(rename_all = "Train-Case")] struct A { a: u8 }"#;
    let read = Container::read(&item(source).attrs).map(|_| ());
    let names = "`lowercase`, `UPPERCASE`, `PascalCase`, `camelCase`, `snake_case`, `SCREAMING_SNAKE_CASE`, `kebab-case`, `SCREAMING-KEBAB-CASE`";
    assert_eq!(
        refusal(read),
        one(
            &format!("`Train-Case` is no rule of serde's `rename_all`: write one of {names}"),
            "\"Train-Case\""
        )
    );
    let source = r#"struct A { #[serde(rename(both = "b"))] a: u8 }"#;
    assert_eq!(
        refusal(named(source)),
        one(
            "serde takes `serialize = \"…\"` and `deserialize = \"…\"` here",
            "both"
        )
    );
}
