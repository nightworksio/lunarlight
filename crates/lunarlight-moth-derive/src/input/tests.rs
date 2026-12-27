use super::*;
use crate::testing::{faults, flat, one, refusal, tokens};

const TEST: Derive = Derive {
    name: "Named",
    attribute: "column",
    words: &["name"],
    example: "name = \"…\"",
    housed: false,
};

/// What a source that is no struct the derive reads is refused with, and
/// where.
fn refused(source: &str) -> Vec<(String, String)> {
    refusal(Shape::read(tokens(source), &TEST))
}

/// What each fault kept says, in order.
fn said(kept: Faults) -> Vec<String> {
    let kept = kept.done().err().map(faults).unwrap_or_default();
    kept.into_iter().map(|(says, _)| says).collect()
}

fn ty(written: &str) -> Type {
    syn::parse_str(written).expect("the text is a type")
}

/// `written`, as the type `wrapper<…>` wraps, where it wraps one.
fn wrapped(written: &str, wrapper: &str) -> Option<String> {
    let outer = ty(written);
    inner(&outer, wrapper).map(|found| quote::quote!(#found).to_string())
}

#[test]
fn a_struct_is_read_as_its_name_and_its_named_fields_in_order() {
    let source = "/// A note.\n#[derive(Debug)]\n#[serde(deny_unknown_fields)]\npub struct Note {\n    pub id: i64,\n    #[column(name = \"by\")]\n    r#type: Option<String>,\n}";
    let shape = Shape::read(tokens(source), &TEST).expect("the struct is read");
    assert_eq!(shape.ident, "Note");
    let names: Vec<String> = shape
        .fields
        .iter()
        .map(|(ident, _)| ident.to_string())
        .collect();
    assert_eq!(names, ["id", "r#type"]);
    assert_eq!(shape.fields[0].1.attrs.len(), 0);
    assert_eq!(shape.fields[1].1.attrs.len(), 1);
    assert_eq!(
        wrapped("Option<String>", "Option").as_deref(),
        Some("String")
    );
}

#[test]
fn an_item_that_is_no_struct_is_refused() {
    let says = "`Named` is derived for a struct with named fields, and this is no struct: write `impl Named` by hand";
    for (source, at) in [
        ("enum Kind { One, Two }", "enum"),
        ("union Either { one: u8, two: i8 }", "union"),
        ("pub(crate) enum Kind { One }", "enum"),
    ] {
        assert_eq!(
            refused(source),
            [(says.to_owned(), at.to_owned())],
            "{source}"
        );
    }
}

#[test]
fn an_attribute_of_the_derive_on_the_struct_is_refused_where_it_stands() {
    assert_eq!(
        refused("#[derive(Debug)]\n#[column(name = \"notes\")]\nstruct Note { id: i64 }"),
        [(
            "`#[column(…)]` is written on a field, and this one is on `Note`: move it to the field it is about"
                .to_owned(),
            "#[column(name = \"notes\")]".to_owned()
        )]
    );
    // Another's attribute on the struct is none of the derive's.
    assert_eq!(
        refused("#[columns(name = \"notes\")]\nstruct Note { id: i64 }"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn a_struct_that_takes_a_parameter_is_refused_at_its_parameters() {
    let says = "`Named` is derived for a struct that takes no parameter: write `impl Named for Note<…>` by hand";
    for (source, at) in [
        ("struct Note<T> { id: T }", "<T>"),
        ("struct Note<'a> { id: &'a str }", "<'a>"),
        (
            "struct Note<const N: usize> { id: [u8; N] }",
            "<const N: usize>",
        ),
    ] {
        assert_eq!(
            refused(source),
            [(says.to_owned(), at.to_owned())],
            "{source}"
        );
    }
}

#[test]
fn a_struct_with_no_named_field_is_refused_at_its_name() {
    let says = "`Named` is derived for a struct with named fields, and `Note` has none: write `impl Named for Note` by hand";
    for source in [
        "struct Note;",
        "struct Note {}",
        "struct Note(i64, String);",
        "struct Note();",
    ] {
        assert_eq!(
            refused(source),
            [(says.to_owned(), "Note".to_owned())],
            "{source}"
        );
    }
    assert_eq!(
        refused("struct Note { id: i64 }"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn faults_are_kept_in_order_and_handed_back_as_one() {
    assert!(Faults::default().done().is_ok());
    let at = proc_macro2::Span::call_site();
    let mut kept = Faults::default();
    kept.keep(Error::new(at, "one"));
    assert_eq!(said(kept), ["one"]);
    let mut kept = Faults::default();
    kept.keep(Error::new(at, "one"));
    kept.keep(Error::new(at, "two"));
    kept.keep(Error::new(at, "three"));
    assert_eq!(said(kept), ["one", "two", "three"]);
}

#[test]
fn a_wrapper_is_read_by_the_last_name_of_its_path_and_its_one_type() {
    for (written, found) in [
        ("Option<i32>", Some("i32")),
        ("std::option::Option<i32>", Some("i32")),
        ("::core::option::Option<String>", Some("String")),
        ("(Option<i32>)", Some("i32")),
        ("((Option<i32>))", Some("i32")),
        ("Option<Option<i32>>", Some("Option < i32 >")),
        ("Vec<i32>", None),
        ("option::Maybe<i32>", None),
        ("Option", None),
        ("i32", None),
        ("Option<'static>", None),
        ("Option<i32, u8>", None),
        ("Option<3>", None),
        ("Option::<i32>::Item", None),
        ("&Option<i32>", None),
        ("[Option<i32>; 2]", None),
        ("fn(i32) -> Option<i32>", None),
        // Arguments in parentheses are a trait's, so a type is written
        // with them only as a trait object.
        ("dyn Option(i32)", None),
    ] {
        assert_eq!(wrapped(written, "Option").as_deref(), found, "{written}");
    }
    assert_eq!(wrapped("Vec<i32>", "Vec").as_deref(), Some("i32"));
    assert_eq!(wrapped("Option<i32>", "Vec"), None);
}

#[test]
fn a_type_a_macro_handed_on_is_read_through_its_group() {
    let group = |elem: Type| {
        Type::Group(syn::TypeGroup {
            attrs: Vec::new(),
            group_token: syn::token::Group::default(),
            elem: Box::new(elem),
        })
    };
    let once = group(ty("Option<i32>"));
    assert!(inner(&once, "Option").is_some());
    let twice = group(group(ty("(Option<i32>)")));
    assert!(inner(&twice, "Option").is_some());
    assert!(matches!(bare(&twice), Type::Path(_)));
    assert!(inner(&group(ty("i32")), "Option").is_none());
}

#[test]
fn an_impl_is_handed_on_as_it_is_and_a_fault_as_an_error_of_the_compilers() {
    let written = handed(Ok(tokens("impl Named for Note {}")));
    assert_eq!(
        written.to_string(),
        tokens("impl Named for Note {}").to_string()
    );
    let fault = Error::new(proc_macro2::Span::call_site(), "write it by hand");
    let refused: String = handed(Err(fault)).to_string().split_whitespace().collect();
    assert_eq!(refused, "::core::compile_error!{\"writeitbyhand\"}");
}

/// The path a struct says the trait's crate by, or what it is refused with.
fn home(source: &str) -> Result<Option<String>, Vec<(String, String)>> {
    let housed = Derive {
        housed: true,
        ..TEST
    };
    let shape = Shape::read(tokens(source), &housed).map_err(faults)?;
    Ok(shape.home.map(|home| flat(&quote::quote!(#home))))
}

#[test]
fn a_struct_says_the_crate_its_trait_is_reached_by() {
    for (said, path) in [
        ("lunarlight_typed", "lunarlight_typed"),
        ("::lunarlight_typed", "::lunarlight_typed"),
        ("lunarlight::typed", "lunarlight::typed"),
        ("crate::types", "crate::types"),
    ] {
        let source = format!("#[column(crate = \"{said}\",)]\nstruct Note {{ id: i64 }}");
        assert_eq!(home(&source), Ok(Some(path.to_owned())), "{said}");
    }
    assert_eq!(home("#[columns]\nstruct Note { id: i64 }"), Ok(None));
}

#[test]
fn a_crate_that_is_said_badly_or_twice_or_of_a_derive_that_takes_none_is_refused() {
    let refused = |attributes: &str| home(&format!("{attributes}\nstruct Note {{ id: i64 }}"));
    let says = "`crate` takes the path of the crate that holds the trait: write `crate = \"lunarlight_typed\"`";
    for text in ["\"\"", "\"a b\"", "\"lunarlight-typed\""] {
        let attribute = format!("#[column(crate = {text})]");
        assert_eq!(refused(&attribute), Err(one(says, text)));
    }
    let twice = "#[column(crate = \"a\")] #[column(crate = \"b\")]";
    assert_eq!(
        refused(twice),
        Err(one(
            "`crate` is written twice on `Note`: write it once",
            "#[column(crate = \"b\")]"
        ))
    );
    let misplaced = "`#[column(…)]` is written on a field, and this one is on `Note`: move it to the field it is about";
    for attribute in [
        "#[column(name = \"notes\")]",
        "#[column(crate)]",
        "#[column(crate = 5)]",
        "#[column(crate = \"a\", name = \"b\")]",
        "#[column]",
    ] {
        assert_eq!(
            refused(attribute),
            Err(one(misplaced, attribute)),
            "{attribute}"
        );
    }
    let source = "#[column(crate = \"a\")]\nstruct Note { id: i64 }";
    assert_eq!(
        refusal(Shape::read(tokens(source), &TEST)),
        one(misplaced, "#[column(crate = \"a\")]")
    );
}
