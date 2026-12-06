use super::*;

fn read(tag: &str) -> Result<Element<'_>, Kind> {
    let empty = tag.ends_with("/>");
    start(tag, 0..tag.len(), empty, Entities::Refused).map_err(|error| error.reason())
}

fn wrong_at(tag: &str) -> (Kind, usize) {
    let error = start(tag, 0..tag.len(), tag.ends_with("/>"), Entities::Refused)
        .expect_err("it is refused");
    (error.reason(), error.at())
}

#[test]
fn each_attribute_knows_where_its_name_and_its_value_are() {
    let tag = "<ab b='1 &amp; 2'\n\tc = \"x\" d=''/>";
    let element = read(tag).unwrap();
    assert_eq!(element.name(), "ab");
    assert_eq!(element.name_span(), 1..3);
    assert!(element.is_self_closing());
    let [b, c, d] = element.attributes() else {
        panic!("three attributes")
    };
    assert_eq!(
        (b.name(), b.name_span(), b.value_span()),
        ("b", 4..5, 7..16)
    );
    assert_eq!(&tag[b.value_span()], "1 &amp; 2");
    assert_eq!(b.value(), "1 & 2");
    assert_eq!(b.quote(), Quote::Single);
    assert_eq!(&tag[b.outer()], "b='1 &amp; 2'");
    assert_eq!(&tag[c.outer()], "c = \"x\"");
    assert_eq!((c.value(), c.quote()), ("x", Quote::Double));
    assert_eq!((d.value(), d.value_span()), ("", 30..30));
}

#[test]
fn a_tag_without_attributes_may_end_in_space() {
    for tag in ["<a>", "<a >", "<a\n/>", "<a x='1' >"] {
        assert!(read(tag).is_ok(), "{tag}");
    }
    assert!(!read("<a>").unwrap().is_self_closing());
}

#[test]
fn what_a_tag_holds_is_held_to_the_grammar() {
    let cases = [
        ("<>", Kind::Syntax, 0),
        ("< a/>", Kind::Syntax, 0),
        ("<a/ >", Kind::Syntax, 0),
        ("<1a>", Kind::Syntax, 0),
        ("<a b='1'c='2'/>", Kind::Syntax, 8),
        ("<a 1='1'>", Kind::Syntax, 3),
        ("<a b>", Kind::Syntax, 4),
        ("<a b c='1'>", Kind::Syntax, 5),
        ("<a b=>", Kind::Syntax, 5),
        ("<a b=1>", Kind::Syntax, 5),
        ("<a b='1>", Kind::Syntax, 5),
        ("<a b='<'>", Kind::Syntax, 6),
        ("<a b='&nbsp;'>", Kind::Entity, 6),
        ("<a b='&#0;'>", Kind::Character, 6),
        ("<a b='1' b=\"2\">", Kind::DuplicateAttribute, 9),
        ("<a x:b='1' x:b='2'>", Kind::DuplicateAttribute, 11),
    ];
    for (tag, kind, at) in cases {
        assert_eq!(wrong_at(tag), (kind, at), "{tag}");
    }
    // Two prefixes are two names, whatever namespace each stands for.
    assert!(read("<a x:b='1' y:b='2'>").is_ok());
}

#[test]
fn a_value_s_spaces_and_references_are_read() {
    let element = read("<a b='\t1\r\n2&#10;' c=\"it's\" d='\"'>").unwrap();
    assert_eq!(element.value("b"), Some(" 1 2\n"));
    assert_eq!(element.value("c"), Some("it's"));
    assert_eq!(element.value("d"), Some("\""));
    assert_eq!(element.value("e"), None);
    assert_eq!(
        element.attribute("c").map(Attribute::quote),
        Some(Quote::Double)
    );
}

#[test]
fn a_prefix_is_read_from_a_name() {
    let element = read("<ns2:Amt ns2:Ccy='EUR' Ccy='USD'>").unwrap();
    assert_eq!((element.prefix(), element.local()), (Some("ns2"), "Amt"));
    let [prefixed, plain] = element.attributes() else {
        panic!("two attributes")
    };
    assert_eq!((prefixed.prefix(), prefixed.local()), (Some("ns2"), "Ccy"));
    assert_eq!((plain.prefix(), plain.local()), (None, "Ccy"));
    assert_eq!(element.value("ns2:Ccy"), Some("EUR"));
    assert_eq!(element.value("Ccy"), Some("USD"));
}

#[test]
fn many_attributes_are_read_in_time_linear_in_the_tag() {
    let names = (0..20_000)
        .map(|n| format!(" a{n}='{n}'"))
        .collect::<Vec<_>>()
        .concat();
    let tag = format!("<a{names}/>");
    assert_eq!(
        read(&tag).map(|element| element.attributes().len()),
        Ok(20_000)
    );
    let repeated = format!("<a{names} a19999='x'/>");
    assert_eq!(read(&repeated).map(|_| ()), Err(Kind::DuplicateAttribute));
}
