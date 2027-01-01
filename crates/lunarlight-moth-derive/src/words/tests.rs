use super::*;
use crate::testing::{one, refusal};

/// A derive of three words, one of each kind a word is.
const TEST: Derive = Derive {
    name: "Named",
    attribute: "column",
    words: &["name", "optional", "least"],
    example: "name = \"…\"",
    housed: false,
};

/// The words of the one field of a struct, written under `attributes`.
fn read(attributes: &str) -> syn::Result<Words> {
    let source = format!("struct Note {{\n{attributes}\nowner: String\n}}");
    let item: syn::ItemStruct = syn::parse_str(&source).expect("the source is a struct");
    let field = item.fields.iter().next().expect("the struct has a field");
    Words::read(&field.attrs, &TEST)
}

/// The words of a field that is written well.
fn words(attributes: &str) -> Words {
    read(attributes).unwrap_or_else(|fault| panic!("{attributes}: {fault}"))
}

/// What a field written badly is refused with, and where.
fn refused(attributes: &str) -> Vec<(String, String)> {
    refusal(read(attributes))
}

fn keys(words: &Words) -> Vec<String> {
    words.keys().map(ToString::to_string).collect()
}

#[test]
fn a_field_with_no_attribute_of_the_derive_has_no_word() {
    for attributes in [
        "",
        "/// Who wrote it.",
        "#[serde(rename = \"by\")]",
        "#[doc = \"Who wrote it.\"] #[serde(default)] #[columns(name = 5)]",
    ] {
        let words = words(attributes);
        assert_eq!(keys(&words), Vec::<String>::new(), "{attributes}");
        assert!(words.text("name").unwrap().is_none());
        assert!(words.whole("least").unwrap().is_none());
        assert!(words.flag("optional").unwrap().is_none());
    }
}

#[test]
fn the_words_of_every_attribute_of_the_derive_are_read_in_order() {
    let words = words("#[column(optional, name = \"by\",)] /// Who.\n #[column(least = 3)]");
    assert_eq!(keys(&words), ["optional", "name", "least"]);
    assert_eq!(
        words.text("name").unwrap().map(LitStr::value),
        Some("by".to_owned())
    );
    assert_eq!(
        words.whole("least").unwrap().map(|(least, _)| least),
        Some(3)
    );
    assert!(words.flag("optional").unwrap().is_some());
    // A word the field does not write is none, whatever the others are.
    let refused = words.text("least").unwrap_err().to_string();
    assert!(refused.starts_with("`least` takes a text"), "{refused}");
    assert!(words.text("other").unwrap().is_none());
}

#[test]
fn an_attribute_that_holds_no_word_is_refused_where_it_stands() {
    let says = "`#[column]` says nothing here: write `#[column(name = \"…\")]`, or leave it out";
    for attribute in ["#[column]", "#[column()]", "#[column = \"by\"]"] {
        assert_eq!(refused(attribute), one(says, attribute), "{attribute}");
    }
    // The one that holds a word, beside it, does not pass for it.
    assert_eq!(
        refused("#[column(optional)] #[column]"),
        one(says, "#[column]")
    );
}

#[test]
fn an_attribute_that_is_not_words_parted_by_commas_is_refused_at_what_is_off() {
    let opens = "`#[column(…)]` holds words parted by commas, each alone or given a literal, and this is none (";
    let closes = "): write `#[column(name = \"…\")]`";
    for (attribute, at) in [
        ("#[column(name \"by\")]", "\"by\""),
        ("#[column(5)]", "5"),
        ("#[column(name = by)]", "by"),
        ("#[column(name = \"by\" optional)]", "optional"),
        ("#[column(name: \"by\")]", ":"),
        ("#[column(crate::name)]", "crate"),
    ] {
        let found = refused(attribute);
        assert_eq!(found.len(), 1, "{attribute}");
        let (says, pointed) = &found[0];
        assert!(says.starts_with(opens), "{attribute}: {says}");
        assert!(says.ends_with(closes), "{attribute}: {says}");
        assert!(
            says.len() > opens.len() + closes.len(),
            "{attribute}: {says}"
        );
        assert_eq!(pointed, at, "{attribute}");
    }
    // A word given nothing after its `=` is off at the end of the words.
    let cut = refused("#[column(name = )]");
    assert_eq!(cut.len(), 1);
    assert!(cut[0].0.starts_with(opens), "{}", cut[0].0);
}

#[test]
fn a_word_the_derive_does_not_know_is_refused_by_its_name() {
    assert_eq!(
        refused("#[column(rename = \"by\")]"),
        one(
            "`rename` is no word of `#[column(…)]`: write one of `name`, `optional`, `least`",
            "rename"
        )
    );
    assert_eq!(refused("#[column(optional, Name)]").len(), 1);
    assert_eq!(refused("#[column(optional, Name)]")[0].1, "Name");
}

#[test]
fn a_word_written_twice_on_one_field_is_refused_at_the_second() {
    let says = "`name` is written twice on one field: write it once";
    assert_eq!(
        refused("#[column(name = \"by\", name = \"of\")]"),
        one(says, "name")
    );
    assert_eq!(
        refused("#[column(name = \"by\")] #[column(optional)] #[column(name)]"),
        one(says, "name")
    );
    // Another word beside it is no second one.
    assert_eq!(
        refused("#[column(name = \"by\", optional)]"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn a_text_is_a_string_and_nothing_else() {
    let says = "`name` takes a text: write `name = \"…\"`";
    assert_eq!(
        refusal(words("#[column(name)]").text("name")),
        one(says, "name")
    );
    for (given, at) in [
        ("5", "5"),
        ("true", "true"),
        ("b\"by\"", "b\"by\""),
        ("'b'", "'b'"),
    ] {
        let words = words(&format!("#[column(name = {given})]"));
        assert_eq!(refusal(words.text("name")), one(says, at), "{given}");
    }
    assert_eq!(
        words("#[column(name = \"\")]")
            .text("name")
            .unwrap()
            .map(LitStr::value),
        Some(String::new())
    );
}

#[test]
fn a_whole_number_is_an_integer_an_i128_holds() {
    for (given, whole) in [
        ("0", 0),
        ("7", 7),
        ("-7", -7),
        ("1_000", 1000),
        ("0x10", 16),
        ("5u8", 5),
        ("170141183460469231731687303715884105727", i128::MAX),
        ("-170141183460469231731687303715884105728", i128::MIN),
    ] {
        let words = words(&format!("#[column(least = {given})]"));
        let (read, at) = words.whole("least").unwrap().expect("the word is written");
        assert_eq!(read, whole, "{given}");
        assert_eq!(at.source_text().as_deref(), Some(given));
    }
    let says = "`least` takes a whole number: write `least = 1`";
    assert_eq!(
        refusal(words("#[column(least)]").whole("least")),
        one(says, "least")
    );
    for given in [
        "\"3\"",
        "1.5",
        "true",
        "170141183460469231731687303715884105728",
    ] {
        let words = words(&format!("#[column(least = {given})]"));
        assert_eq!(refusal(words.whole("least")), one(says, given), "{given}");
    }
}

#[test]
fn a_flag_stands_alone() {
    let flagged = words("#[column(optional)]");
    let at = flagged
        .flag("optional")
        .unwrap()
        .expect("the word is written");
    assert_eq!(at.source_text().as_deref(), Some("optional"));
    for given in ["true", "\"yes\"", "1"] {
        let words = words(&format!("#[column(optional = {given})]"));
        assert_eq!(
            refusal(words.flag("optional")),
            one("`optional` takes no value: write `optional` alone", given),
            "{given}"
        );
    }
}

#[test]
fn a_field_is_named_by_its_word_or_by_itself() {
    let field = |name: &str| syn::parse_str::<Ident>(name).expect("the name is one");
    let named = |attributes: &str, name: &str| {
        words(attributes)
            .name(&field(name), "column")
            .map(|(name, at)| (name, at.source_text().unwrap_or_default()))
    };
    assert_eq!(
        named("", "owner").unwrap(),
        ("owner".to_owned(), "owner".to_owned())
    );
    assert_eq!(
        named("#[column(optional)]", "r#type").unwrap(),
        ("type".to_owned(), "r#type".to_owned())
    );
    assert_eq!(
        named("#[column(name = \"Owner Name\")]", "owner").unwrap(),
        ("Owner Name".to_owned(), "\"Owner Name\"".to_owned())
    );
    assert_eq!(
        refusal(named("#[column(name = \"\")]", "r#type")),
        one(
            "a column has a name: write it, or leave `name` out to take the field's, `type`",
            "\"\""
        )
    );
    assert_eq!(
        refusal(named("#[column(name = 5)]", "owner")),
        one("`name` takes a text: write `name = \"…\"`", "5")
    );
    let member = words("#[column(name = \"\")]").name(&field("owner"), "member");
    assert_eq!(
        refusal(member)[0].0,
        "a member has a name: write it, or leave `name` out to take the field's, `owner`"
    );
}
