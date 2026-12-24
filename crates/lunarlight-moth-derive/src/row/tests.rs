use super::*;
use crate::input::handed;
use crate::testing::{flat, one, refusal, tokens};

/// What a struct written badly is refused with, and where.
fn refused(source: &str) -> Vec<(String, String)> {
    refusal(derive(tokens(source)))
}

#[test]
fn the_derive_writes_the_impl_a_hand_writes() {
    let source = r#"
        /// A note, as a row of `notes` holds it.
        #[derive(Debug, PartialEq)]
        pub struct Note {
            /// Its key.
            pub id: i64,
            #[column(name = "Owner Name")]
            owner: String,
            #[column(optional)]
            rank: Option<i32>,
            #[serde(skip)]
            #[column(optional)]
            #[column(name = "nick_name")]
            nick: std::option::Option<String>,
            r#type: Option<Vec<u8>>,
        }
    "#;
    let by_hand = r#"
        #[automatically_derived]
        impl ::lunarlight_moth_sql::Named for Note {
            fn named(
                columns: &mut ::lunarlight_moth_sql::Columns<'_>,
            ) -> ::core::result::Result<Self, ::lunarlight_moth_sql::SqlError> {
                ::core::result::Result::Ok(Self {
                    id: columns.get::<i64>("id")?,
                    owner: columns.get::<String>("Owner Name")?,
                    rank: match columns.get::<Option<i32>>("rank") {
                        ::core::result::Result::Err(::lunarlight_moth_sql::SqlError::Missing { .. }) => {
                            ::core::option::Option::None
                        }
                        read => read?,
                    },
                    nick: match columns.get::<std::option::Option<String>>("nick_name") {
                        ::core::result::Result::Err(::lunarlight_moth_sql::SqlError::Missing { .. }) => {
                            ::core::option::Option::None
                        }
                        read => read?,
                    },
                    r#type: columns.get::<Option<Vec<u8>>>("type")?,
                })
            }
        }
    "#;
    let written = derive(tokens(source)).expect("the struct is derived");
    assert_eq!(flat(&written), flat(&tokens(by_hand)));
    assert_eq!(flat(&handed(derive(tokens(source)))), flat(&written));
}

#[test]
fn a_struct_of_one_field_reads_one_column() {
    let written = derive(tokens("struct Count { r#count: u64 }")).expect("the struct is derived");
    let by_hand = r#"
        #[automatically_derived]
        impl ::lunarlight_moth_sql::Named for Count {
            fn named(
                columns: &mut ::lunarlight_moth_sql::Columns<'_>,
            ) -> ::core::result::Result<Self, ::lunarlight_moth_sql::SqlError> {
                ::core::result::Result::Ok(Self { r#count: columns.get::<u64>("count")?, })
            }
        }
    "#;
    assert_eq!(flat(&written), flat(&tokens(by_hand)));
}

#[test]
fn a_fault_is_handed_to_the_compiler_as_an_error_and_no_impl() {
    let written = flat(&handed(derive(tokens("struct Note(i64);"))));
    assert!(written.contains("compile_error!"), "{written}");
    assert!(written.contains("`Named`isderivedforastruct"), "{written}");
    assert!(!written.contains("lunarlight_moth_sql"), "{written}");
}

#[test]
fn an_optional_column_is_read_into_an_option_alone() {
    let says = |field: &str| {
        format!(
            "`optional` reads a column the statement leaves out as `None`, and `{field}` is no `Option`: write its type as `Option<…>`, or leave `optional` out"
        )
    };
    assert_eq!(
        refused("struct Note { #[column(optional)] rank: i32 }"),
        one(&says("rank"), "i32")
    );
    assert_eq!(
        refused("struct Note { #[column(optional, name = \"by\")] owner: Vec<Option<u8>> }"),
        one(&says("owner"), "Vec<Option<u8>>")
    );
    assert_eq!(
        refused("struct Note { #[column(optional)] rank: Option<i32> }"),
        Vec::<(String, String)>::new()
    );
    assert_eq!(
        refused("struct Note { rank: i32, other: Option<i32> }"),
        Vec::<(String, String)>::new()
    );
    assert_eq!(
        refused("struct Note { #[column(optional = true)] rank: Option<i32> }"),
        one("`optional` takes no value: write `optional` alone", "true")
    );
}

#[test]
fn a_column_is_named_by_a_text_of_a_character_or_more() {
    assert_eq!(
        refused("struct Note { #[column(name = \"\")] id: i64 }"),
        one(
            "a column has a name: write it, or leave `name` out to take the field's, `id`",
            "\"\""
        )
    );
    assert_eq!(
        refused("struct Note { #[column(name = id)] id: i64 }").len(),
        1
    );
    assert_eq!(
        refused("struct Note { #[column(name)] id: i64 }"),
        one("`name` takes a text: write `name = \"…\"`", "name")
    );
    assert_eq!(
        refused("struct Note { #[column(rename = \"key\")] id: i64 }"),
        one(
            "`rename` is no word of `#[column(…)]`: write one of `name`, `optional`",
            "rename"
        )
    );
    assert_eq!(
        refused("struct Note { #[column] id: i64 }"),
        one(
            "`#[column]` says nothing here: write `#[column(name = \"…\", optional)]`, or leave it out",
            "#[column]"
        )
    );
}

#[test]
fn two_fields_of_one_column_are_refused_at_the_second() {
    let says = |column: &str, field: &str| {
        format!(
            "the column `{column}` is read by the field `{field}` already, and a row hands a value to one field: read it once, or give this field another `name`"
        )
    };
    assert_eq!(
        refused("struct Note { id: i64, #[column(name = \"id\")] key: i64 }"),
        one(&says("id", "id"), "\"id\"")
    );
    assert_eq!(
        refused("struct Note { #[column(name = \"key\")] id: i64, other: bool, key: i64 }"),
        one(&says("key", "id"), "key")
    );
    // A row's columns are compared whatever the case of their letters.
    assert_eq!(
        refused("struct Note { owner: String, #[column(name = \"OWNER\")] by: String }"),
        one(&says("OWNER", "owner"), "\"OWNER\"")
    );
    assert_eq!(
        refused("struct Note { owner: String, #[column(name = \"owners\")] by: String }"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn every_fault_of_a_struct_is_said_at_once_in_the_order_of_its_fields() {
    let source = "struct Note {\n#[column(optional)] id: i64,\nfine: bool,\n#[column(name = \"\")] owner: String,\n#[column(name = \"FINE\")] other: bool,\n}";
    let found: Vec<String> = refused(source).into_iter().map(|(_, at)| at).collect();
    assert_eq!(found, ["i64", "\"\"", "\"FINE\""]);
}

#[test]
fn a_struct_the_derive_does_not_read_is_refused_by_the_derives_name() {
    assert_eq!(
        refused("struct Note;"),
        one(
            "`Named` is derived for a struct with named fields, and `Note` has none: write `impl Named for Note` by hand",
            "Note"
        )
    );
    assert_eq!(
        refused("#[column(name = \"notes\")] struct Note { id: i64 }")[0].0,
        "`#[column(…)]` is written on a field, and this one is on `Note`: move it to the field it is about"
    );
    assert_eq!(
        refused("struct Note<'a> { id: &'a str }")[0].0,
        "`Named` is derived for a struct that takes no parameter: write `impl Named for Note<…>` by hand"
    );
    assert_eq!(refused("enum Note { One }").len(), 1);
}
