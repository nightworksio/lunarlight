use super::*;
use crate::input::handed;
use crate::testing::{flat, one, refusal, tokens};

/// The member the one field of a struct is, written as `field`, with
/// each type of the contract it names.
fn read(field: &str) -> syn::Result<(Member, Vec<String>)> {
    let source = format!("struct Note {{\n{field}\n}}");
    let item: syn::ItemStruct = syn::parse_str(&source).expect("the source is a struct");
    let field = item.fields.iter().next().expect("the struct has a field");
    let ident = field.ident.as_ref().expect("the field has a name");
    let mut uses = Vec::new();
    let member = Member::read(ident, field, &Container::default(), &mut uses)?;
    let member = member.expect("the field is a member");
    let uses = uses.iter().map(|ty| quote!(#ty).to_string()).collect();
    Ok((member, uses))
}

/// The schema of the member a field written well is.
fn schema(field: &str) -> String {
    match read(field) {
        Ok((member, _)) => member.schema,
        Err(fault) => panic!("{field}: {fault}"),
    }
}

/// What a field written badly is refused with, and where.
fn refused(field: &str) -> Vec<(String, String)> {
    refusal(read(field))
}

/// The same, of a whole struct.
fn refuses(source: &str) -> Vec<(String, String)> {
    refusal(derive(tokens(source)))
}

/// A field of each kind a member is, and what a message calls it.
const KINDS: [(&str, &str); 6] = [
    ("String", "a `String`"),
    ("bool", "a `bool`"),
    ("i32", "an `i32`"),
    ("f64", "a number"),
    ("Vec<String>", "a list"),
    ("Owner", "a type of its own"),
];

#[test]
fn the_formats_are_those_a_schema_asserts() {
    assert_eq!(FORMATS, lunarlight_schema::FORMATS);
}

#[test]
fn the_derive_writes_the_impl_a_hand_writes() {
    let source = r#"
        /// A note to be written.
        #[derive(Debug, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct NewNote {
            /// What it says.
            #[schema(min_length = 1, max_length = 80)]
            text: String,
            #[serde(rename = "ownerEmail")]
            #[schema(name = "ownerEmail", format = "email")]
            email: Option<String>,
            #[schema(minimum = 1)]
            #[schema(maximum = 5)]
            stars: u8,
            tags: Vec<String>,
            #[schema(optional)]
            pinned: bool,
            owner: crate::Owner,
            seen: Vec<Seen>,
            weight: f64,
            r#type: i64,
        }
    "#;
    let by_hand = r#"
        #[automatically_derived]
        impl ::lunarlight_moth_contract::Typed for NewNote {
            const NAME: &'static str = "NewNote";
            const SCHEMA: &'static str = {
                const PIECES: &[&str] = &[
                    "{\"type\":\"object\",\"properties\":{\"text\":{\"type\":\"string\",\"minLength\":1,\"maxLength\":80},\"ownerEmail\":{\"type\":\"string\",\"format\":\"email\"},\"stars\":{\"type\":\"integer\",\"format\":\"uint8\",\"minimum\":1,\"maximum\":5},\"tags\":{\"type\":\"array\",\"items\":{\"type\":\"string\"}},\"pinned\":{\"type\":\"boolean\"},\"owner\":{\"$ref\":",
                    <crate::Owner as ::lunarlight_moth_contract::Typed>::NAME,
                    "},\"seen\":{\"type\":\"array\",\"items\":{\"$ref\":",
                    <Seen as ::lunarlight_moth_contract::Typed>::NAME,
                    "}},\"weight\":{\"type\":\"number\"},\"type\":{\"type\":\"integer\"}},\"required\":[\"text\",\"stars\",\"tags\",\"owner\",\"seen\",\"weight\",\"type\"]}"
                ];
                const BYTES: &[u8] = &::lunarlight_moth_contract::Types::join::<{ ::lunarlight_moth_contract::Types::measure(PIECES) }>(PIECES);
                ::lunarlight_moth_contract::Types::text(BYTES)
            };
            fn uses(types: &mut ::lunarlight_moth_contract::Types) {
                types.add::<crate::Owner>();
                types.add::<Seen>();
            }
        }
    "#;
    let written = derive(tokens(source)).expect("the struct is derived");
    assert_eq!(flat(&written), flat(&tokens(by_hand)));
    assert_eq!(flat(&handed(derive(tokens(source)))), flat(&written));
}

#[test]
fn a_struct_that_names_no_type_writes_no_uses_and_one_of_no_required_member_no_list() {
    let source = "struct r#Loop { r#in: Option<bool>, #[schema(optional)] out: Vec<u8> }";
    let by_hand = r#"
        #[automatically_derived]
        impl ::lunarlight_moth_contract::Typed for r#Loop {
            const NAME: &'static str = "Loop";
            const SCHEMA: &'static str = "{\"type\":\"object\",\"properties\":{\"in\":{\"type\":\"boolean\"},\"out\":{\"type\":\"array\",\"items\":{\"type\":\"integer\",\"format\":\"uint8\",\"minimum\":0,\"maximum\":255}}}}";
        }
    "#;
    let written = derive(tokens(source)).expect("the struct is derived");
    assert_eq!(flat(&written), flat(&tokens(by_hand)));
}

#[test]
fn a_struct_that_says_its_crate_is_typed_by_that_one() {
    let source = r#"
        #[schema(crate = "lunarlight::typed")]
        struct Note { owner: Owner }
    "#;
    let by_hand = r#"
        #[automatically_derived]
        impl lunarlight::typed::Typed for Note {
            const NAME: &'static str = "Note";
            const SCHEMA: &'static str = {
                const PIECES: &[&str] = &[
                    "{\"type\":\"object\",\"properties\":{\"owner\":{\"$ref\":",
                    <Owner as lunarlight::typed::Typed>::NAME,
                    "}},\"required\":[\"owner\"]}"
                ];
                const BYTES: &[u8] = &lunarlight::typed::Types::join::<{ lunarlight::typed::Types::measure(PIECES) }>(PIECES);
                lunarlight::typed::Types::text(BYTES)
            };
            fn uses(types: &mut lunarlight::typed::Types) {
                types.add::<Owner>();
            }
        }
    "#;
    let written = derive(tokens(source)).expect("the struct is derived");
    assert_eq!(flat(&written), flat(&tokens(by_hand)));
}

#[test]
fn a_field_of_self_refers_to_the_struct_by_its_name() {
    let source = "struct Tree { children: Vec<Self>, parent: Option<Self> }";
    let by_hand = r#"
        #[automatically_derived]
        impl ::lunarlight_moth_contract::Typed for Tree {
            const NAME: &'static str = "Tree";
            const SCHEMA: &'static str = {
                const PIECES: &[&str] = &[
                    "{\"type\":\"object\",\"properties\":{\"children\":{\"type\":\"array\",\"items\":{\"$ref\":",
                    <Tree as ::lunarlight_moth_contract::Typed>::NAME,
                    "}},\"parent\":{\"$ref\":",
                    <Tree as ::lunarlight_moth_contract::Typed>::NAME,
                    "}},\"required\":[\"children\"]}"
                ];
                const BYTES: &[u8] = &::lunarlight_moth_contract::Types::join::<{ ::lunarlight_moth_contract::Types::measure(PIECES) }>(PIECES);
                ::lunarlight_moth_contract::Types::text(BYTES)
            };
            fn uses(types: &mut ::lunarlight_moth_contract::Types) {
                types.add::<Self>();
                types.add::<Self>();
            }
        }
    "#;
    let written = derive(tokens(source)).expect("the struct is derived");
    assert_eq!(flat(&written), flat(&tokens(by_hand)));
}

#[test]
fn a_place_stands_in_no_text_a_member_writes() {
    // A name the field gives that holds the character a place is: it is
    // escaped, so the one place in the schema is the type's.
    let source = r#"struct Note { #[serde(rename = "a\u{0}b")] owner: Owner }"#;
    let written = flat(&derive(tokens(source)).expect("the struct is derived"));
    assert!(written.contains(r#""{\"type\":\"object\",\"properties\":{\"a\\u0000b\":{\"$ref\":",<Owneras::lunarlight_moth_contract::Typed>::NAME,"}},"#), "{written}");
}

#[test]
fn a_fault_is_handed_to_the_compiler_as_an_error_and_no_impl() {
    let written = flat(&handed(derive(tokens(
        "struct Note { text: &'static str }",
    ))));
    assert!(written.contains("compile_error!"), "{written}");
    assert!(written.contains("`Typed`isderivedoverfields"), "{written}");
    assert!(!written.contains("lunarlight_moth_contract"), "{written}");
}

#[test]
fn each_type_says_its_member() {
    for (ty, said) in [
        ("String", r#"{"type":"string"}"#),
        ("std::string::String", r#"{"type":"string"}"#),
        ("bool", r#"{"type":"boolean"}"#),
        ("f32", r#"{"type":"number"}"#),
        ("f64", r#"{"type":"number"}"#),
        (
            "Vec<bool>",
            r#"{"type":"array","items":{"type":"boolean"}}"#,
        ),
        (
            "Vec<Vec<f64>>",
            r#"{"type":"array","items":{"type":"array","items":{"type":"number"}}}"#,
        ),
        ("Owner", "{\"$ref\":\0}"),
        ("crate::r#Owner", "{\"$ref\":\0}"),
        ("Option<String>", r#"{"type":"string"}"#),
        (
            "Option<Vec<Owner>>",
            "{\"type\":\"array\",\"items\":{\"$ref\":\0}}",
        ),
        ("(String)", r#"{"type":"string"}"#),
    ] {
        assert_eq!(schema(&format!("it: {ty}")), said, "{ty}");
    }
}

/// Each whole number: its name, the least and the most Rust says it
/// holds, and the schema it says of itself.
fn wholes() -> [(&'static str, i128, i128, &'static str); 10] {
    [
        (
            "i8",
            i128::from(i8::MIN),
            i128::from(i8::MAX),
            r#"{"type":"integer","format":"int8","minimum":-128,"maximum":127}"#,
        ),
        (
            "i16",
            i128::from(i16::MIN),
            i128::from(i16::MAX),
            r#"{"type":"integer","format":"int16","minimum":-32768,"maximum":32767}"#,
        ),
        (
            "i32",
            i128::from(i32::MIN),
            i128::from(i32::MAX),
            r#"{"type":"integer","format":"int32","minimum":-2147483648,"maximum":2147483647}"#,
        ),
        (
            "i64",
            i128::from(i64::MIN),
            i128::from(i64::MAX),
            r#"{"type":"integer"}"#,
        ),
        (
            "isize",
            i128::from(i64::MIN),
            i128::from(i64::MAX),
            r#"{"type":"integer","format":"int"}"#,
        ),
        (
            "u8",
            0,
            i128::from(u8::MAX),
            r#"{"type":"integer","format":"uint8","minimum":0,"maximum":255}"#,
        ),
        (
            "u16",
            0,
            i128::from(u16::MAX),
            r#"{"type":"integer","format":"uint16","minimum":0,"maximum":65535}"#,
        ),
        (
            "u32",
            0,
            i128::from(u32::MAX),
            r#"{"type":"integer","format":"uint32","minimum":0,"maximum":4294967295}"#,
        ),
        (
            "u64",
            0,
            i128::from(u64::MAX),
            r#"{"type":"integer","format":"uint64","minimum":0}"#,
        ),
        (
            "usize",
            0,
            i128::from(u64::MAX),
            r#"{"type":"integer","format":"uint","minimum":0}"#,
        ),
    ]
}

#[test]
fn each_whole_number_says_its_width_and_the_bounds_every_reader_holds() {
    let wholes = wholes();
    assert_eq!(WHOLES.len(), wholes.len());
    for (whole, (ty, low, high, said)) in WHOLES.iter().zip(wholes) {
        assert_eq!(whole.rust, ty);
        assert_eq!((whole.low, whole.high), (low, high), "{ty}");
        assert_eq!(schema(&format!("it: {ty}")), said, "{ty}");
        let article = if ty.starts_with('u') { "a" } else { "an" };
        assert_eq!(whole.what, format!("{article} `{ty}`"));
        // Each bound of the type is one a field may write, and the one
        // past it is none.
        for bound in [low, high] {
            let field = format!("#[schema(minimum = {bound}, maximum = {bound})] it: {ty}");
            assert!(schema(&field).contains(&format!("\"minimum\":{bound},\"maximum\":{bound}")));
        }
        let says = |word: &str, bound: i128| {
            format!(
                "`{word}` of {article} `{ty}` is {low} at least and {high} at most, and this is {bound}: write one within that"
            )
        };
        for (word, bound) in [
            ("minimum", low - 1),
            ("minimum", high + 1),
            ("maximum", low - 1),
            ("maximum", high + 1),
        ] {
            assert_eq!(
                refused(&format!("#[schema({word} = {bound})] it: {ty}")),
                one(&says(word, bound), &bound.to_string()),
                "{ty} {word} {bound}"
            );
        }
    }
}

#[test]
fn a_bound_a_field_writes_stands_in_place_of_its_types_own() {
    assert_eq!(
        schema("#[schema(minimum = 1)] it: u8"),
        r#"{"type":"integer","format":"uint8","minimum":1,"maximum":255}"#
    );
    assert_eq!(
        schema("#[schema(maximum = 5)] it: u8"),
        r#"{"type":"integer","format":"uint8","minimum":0,"maximum":5}"#
    );
    assert_eq!(
        schema("#[schema(minimum = -5, maximum = 1_000)] it: i64"),
        r#"{"type":"integer","minimum":-5,"maximum":1000}"#
    );
    assert_eq!(
        schema("#[schema(maximum = 9)] it: Option<u64>"),
        r#"{"type":"integer","format":"uint64","minimum":0,"maximum":9}"#
    );
    // A list's items are held to their type's own, and to no word.
    assert_eq!(
        schema("it: Vec<i8>"),
        r#"{"type":"array","items":{"type":"integer","format":"int8","minimum":-128,"maximum":127}}"#
    );
}

#[test]
fn a_number_is_bounded_by_any_whole_number() {
    assert_eq!(
        schema("#[schema(minimum = 0, maximum = 1)] it: f64"),
        r#"{"type":"number","minimum":0,"maximum":1}"#
    );
    assert_eq!(
        schema("#[schema(minimum = -170141183460469231731687303715884105728)] it: f32"),
        r#"{"type":"number","minimum":-170141183460469231731687303715884105728}"#
    );
    assert_eq!(
        refused("#[schema(minimum = 0.5)] it: f64"),
        one("`minimum` takes a whole number: write `minimum = 1`", "0.5")
    );
}

#[test]
fn a_text_is_held_to_its_length_and_its_format() {
    assert_eq!(
        schema("#[schema(min_length = 0, max_length = 0)] it: String"),
        r#"{"type":"string","minLength":0,"maxLength":0}"#
    );
    assert_eq!(
        schema("#[schema(format = \"uuid\", max_length = 36, min_length = 36)] it: String"),
        r#"{"type":"string","format":"uuid","minLength":36,"maxLength":36}"#
    );
    assert_eq!(
        schema("#[schema(max_length = 18446744073709551616)] it: Option<String>"),
        r#"{"type":"string","maxLength":18446744073709551616}"#
    );
    for word in ["min_length", "max_length"] {
        assert_eq!(
            refused(&format!("#[schema({word} = -1)] it: String")),
            one(
                &format!(
                    "`{word}` of a `String` is 0 at least, and this is -1: write one within that"
                ),
                "-1"
            )
        );
    }
    for format in FORMATS {
        assert_eq!(
            schema(&format!("#[schema(format = \"{format}\")] it: String")),
            format!(r#"{{"type":"string","format":"{format}"}}"#)
        );
    }
}

#[test]
fn a_format_no_schema_asserts_is_refused_with_those_one_does() {
    for format in ["e-mail", "Email", "", "int32"] {
        let found = refused(&format!("#[schema(format = \"{format}\")] it: String"));
        assert_eq!(found.len(), 1, "{format}");
        assert_eq!(found[0].1, format!("\"{format}\""));
        assert!(
            found[0].0.starts_with(&format!(
                "`{format}` is no format a schema asserts: write one of `date-time`, `date`, "
            )),
            "{}",
            found[0].0
        );
        assert!(found[0].0.ends_with("`relative-json-pointer`, `regex`"));
    }
    assert_eq!(
        refused("#[schema(format = 5)] it: String"),
        one("`format` takes a text: write `format = \"…\"`", "5")
    );
}

#[test]
fn a_lower_bound_above_the_higher_is_refused_at_the_higher() {
    assert_eq!(
        refused("#[schema(min_length = 5, max_length = 4)] it: String"),
        one(
            "`max_length` is below `min_length`, so no value meets both: write `max_length` as 5 or more",
            "4"
        )
    );
    assert_eq!(
        refused("#[schema(maximum = -3, minimum = -2)] it: i32"),
        one(
            "`maximum` is below `minimum`, so no value meets both: write `maximum` as -2 or more",
            "-3"
        )
    );
    assert_eq!(
        refused("#[schema(minimum = 2, maximum = 1)] it: f64").len(),
        1
    );
    // The two alike are one value, which meets both.
    assert_eq!(
        schema("#[schema(minimum = 4, maximum = 4)] it: i32"),
        r#"{"type":"integer","format":"int32","minimum":4,"maximum":4}"#
    );
    assert_eq!(
        refused("#[schema(minimum = 3, maximum = 4)] it: f64"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn a_rule_is_of_the_kinds_it_holds_and_refused_of_every_other() {
    let rules = [
        (
            "min_length = 1",
            "min_length",
            [true, false, false, false, false, false],
        ),
        (
            "max_length = 1",
            "max_length",
            [true, false, false, false, false, false],
        ),
        (
            "format = \"date\"",
            "format",
            [true, false, false, false, false, false],
        ),
        (
            "minimum = 1",
            "minimum",
            [false, false, true, true, false, false],
        ),
        (
            "maximum = 1",
            "maximum",
            [false, false, true, true, false, false],
        ),
    ];
    for (written, word, holds) in rules {
        for ((ty, what), held) in KINDS.into_iter().zip(holds) {
            let found = refused(&format!("#[schema({written})] it: {ty}"));
            let says = format!(
                "`{word}` is no rule of {what}, which `it` is: leave it out, or write `impl Typed` by hand"
            );
            let wanted = if held { Vec::new() } else { one(&says, word) };
            assert_eq!(found, wanted, "{written} {ty}");
        }
    }
    // The words that are no rule are of every kind.
    for (ty, _) in KINDS {
        let field =
            format!("#[serde(rename = \"other\")] #[schema(name = \"other\", optional)] it: {ty}");
        assert!(refused(&field).is_empty(), "{ty}");
    }
    // The first rule that is off is the one named, after one that is not.
    assert_eq!(
        refused("#[schema(min_length = 1, maximum = 2, minimum = 1)] it: String")[0].1,
        "maximum"
    );
}

#[test]
fn a_type_the_derive_does_not_read_is_refused_at_the_type() {
    let says = "`Typed` is derived over fields that are a `String`, a `bool`, a number of at most 64 bits, a type that is `Typed`, or a `Vec` or an `Option` of one: write `impl Typed` by hand for any other";
    for (ty, at) in [
        ("&'static str", "&'static str"),
        ("[u8; 4]", "[u8; 4]"),
        ("(String, bool)", "(String, bool)"),
        ("Box<Owner>", "Box<Owner>"),
        ("HashMap<String, String>", "HashMap<String, String>"),
        ("Option<Option<bool>>", "Option<bool>"),
        ("Vec<Option<bool>>", "Option<bool>"),
        ("Vec<&'static str>", "&'static str"),
        ("i128", "i128"),
        ("u128", "u128"),
        ("char", "char"),
        ("Vec<str>", "str"),
    ] {
        assert_eq!(refused(&format!("it: {ty}")), one(says, at), "{ty}");
    }
}

#[test]
fn a_type_of_the_contract_is_used_as_the_field_writes_it() {
    let uses = |field: &str| read(field).map(|(_, uses)| uses).unwrap_or_default();
    assert_eq!(uses("it: Owner"), ["Owner"]);
    assert_eq!(
        uses("it: crate :: models :: Owner"),
        ["crate :: models :: Owner"]
    );
    assert_eq!(uses("it: Option<Vec<Owner>>"), ["Owner"]);
    for known in [
        "String",
        "bool",
        "u8",
        "i64",
        "f64",
        "Vec<f32>",
        "Option<usize>",
    ] {
        assert!(uses(&format!("it: {known}")).is_empty(), "{known}");
    }
}

#[test]
fn a_member_is_required_unless_it_is_an_option_or_optional() {
    let required = |field: &str| read(field).map(|(member, _)| member.required);
    assert!(required("it: String").unwrap());
    assert!(!required("it: Option<String>").unwrap());
    assert!(!required("#[schema(optional)] it: String").unwrap());
    assert_eq!(
        refused("#[schema(optional)] it: Option<String>"),
        one(
            "`it` is an `Option`, which may be left out already: leave `optional` out",
            "optional"
        )
    );
    assert_eq!(
        refused("#[schema(optional = true)] it: String"),
        one("`optional` takes no value: write `optional` alone", "true")
    );
}

#[test]
fn a_member_is_named_by_its_word_or_its_field() {
    let named = |field: &str| {
        read(field)
            .map(|(member, _)| member.name)
            .unwrap_or_default()
    };
    assert_eq!(named("it: bool"), "it");
    assert_eq!(named("r#type: bool"), "type");
    assert_eq!(
        named("#[serde(rename = \"Its Name\")] it: bool"),
        "Its Name"
    );
    assert_eq!(
        refused("#[schema(name = \"\")] it: bool"),
        one(
            "a member has a name: write it, or leave `name` out to take the field's, `it`",
            "\"\""
        )
    );
    assert_eq!(
        refused("#[schema(rename = \"it\")] it: bool")[0].0,
        "`rename` is no word of `#[schema(…)]`: write one of `name`, `optional`, `min_length`, `max_length`, `minimum`, `maximum`, `format`"
    );
    assert_eq!(
        refused("#[schema]\nit: bool"),
        one(
            "`#[schema]` says nothing here: write `#[schema(min_length = 1, max_length = 80)]`, or leave it out",
            "#[schema]"
        )
    );
}

#[test]
fn two_fields_of_one_members_name_are_refused_at_the_second() {
    assert_eq!(
        refuses(
            "struct Note { text: String, #[serde(rename = \"text\")] #[schema(name = \"text\")] body: String }"
        ),
        one(
            "the member `text` is written by a field above: give one of the two another `name`",
            "\"text\""
        )
    );
    assert_eq!(
        refuses("struct Note { #[serde(rename = \"body\")] text: String, body: String }"),
        one(
            "the member `body` is written by a field above: give one of the two another `name`",
            "body"
        )
    );
    // A member's name is told from another by every letter's case.
    assert_eq!(
        refuses("struct Note { text: String, #[serde(rename = \"Text\")] body: String }"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn every_fault_of_a_struct_is_said_at_once_in_the_order_of_its_fields() {
    let source = "struct Note {\n#[schema(minimum = 1)] text: String,\nfine: bool,\n#[schema(maximum = 300)] stars: u8,\n#[serde(rename = \"fine\")] other: char,\n#[serde(rename = \"fine\")] #[schema(name = \"fine\")] last: bool,\n}";
    let found: Vec<String> = refuses(source).into_iter().map(|(_, at)| at).collect();
    assert_eq!(found, ["minimum", "300", "char", "\"fine\""]);
}

#[test]
fn a_struct_the_derive_does_not_read_is_refused_by_the_derives_name() {
    assert_eq!(
        refuses("struct Note(String);"),
        one(
            "`Typed` is derived for a struct with named fields, and `Note` has none: write `impl Typed for Note` by hand",
            "Note"
        )
    );
    assert_eq!(
        refuses("#[schema(name = \"NewNote\")] struct Note { text: String }")[0].0,
        "`#[schema(…)]` is written on a field, and this one is on `Note`: move it to the field it is about"
    );
    assert_eq!(refuses("enum Note { One }").len(), 1);
    assert_eq!(refuses("struct Note<T> { it: T }").len(), 1);
}

#[test]
fn the_derive_names_and_leaves_out_members_as_serde_reads_them() {
    let source = r#"
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Seen {
            first_seen: String,
            #[serde(rename = "by")]
            #[schema(name = "by")]
            seen_by: String,
            #[serde(default)]
            times: u8,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            tags: Vec<String>,
            #[serde(skip)]
            cache: std::cell::Cell<u8>,
        }
    "#;
    let written = flat(&derive(tokens(source)).unwrap());
    let schema = r#"{\"type\":\"object\",\"properties\":{\"firstSeen\":{\"type\":\"string\"},\"by\":{\"type\":\"string\"},\"times\":{\"type\":\"integer\",\"format\":\"uint8\",\"minimum\":0,\"maximum\":255},\"tags\":{\"type\":\"array\",\"items\":{\"type\":\"string\"}}},\"required\":[\"firstSeen\",\"by\"]}"#;
    assert!(written.contains(schema), "{written}");
    let defaulted = r"#[serde(default)] struct Seen { first: String }";
    let written = flat(&derive(tokens(defaulted)).unwrap());
    assert!(!written.contains("required"), "{written}");
}

#[test]
fn a_name_that_is_not_serde_s_is_refused_at_the_name() {
    let says = |name: &str, read: &str| {
        format!(
            "`name` says \"{name}\" and serde reads `seen_by` as \"{read}\": leave `name` out, as the derive takes serde's"
        )
    };
    let renamed =
        r#"struct Seen { #[serde(rename = "by")] #[schema(name = "who")] seen_by: String }"#;
    assert_eq!(refuses(renamed), one(&says("who", "by"), "\"who\""));
    let ruled = r#"#[serde(rename_all = "camelCase")] struct Seen { #[schema(name = "seen_by")] seen_by: String }"#;
    assert_eq!(
        refuses(ruled),
        one(&says("seen_by", "seenBy"), "\"seen_by\"")
    );
}

#[test]
fn a_field_serde_skips_takes_no_schema_word() {
    let source =
        r"struct Seen { #[serde(skip)] #[schema(min_length = 1)] cache: String, kept: String }";
    assert_eq!(
        refuses(source),
        one(
            "serde skips `cache`, so it is no member: leave `#[schema(…)]` out",
            "min_length"
        )
    );
    let flattened = r"struct Seen { #[serde(flatten)] rest: Rest }";
    assert_eq!(
        refuses(flattened),
        one(
            "`#[serde(flatten)]` shapes the body in a way `Typed` does not say: write `impl Typed` by hand",
            "flatten"
        )
    );
    let tagged = r#"#[serde(tag = "kind")] struct Seen { a: String }"#;
    assert_eq!(refuses(tagged).len(), 1);
}
