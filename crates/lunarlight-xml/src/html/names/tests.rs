use super::*;

#[test]
fn a_name_is_folded_to_lower_case() {
    assert_eq!(Name::of("TaBlE").as_str(), "table");
    assert_eq!(Name::of("annotation-XML").as_str(), "annotation-xml");
    assert_eq!(Name::of("\u{e9}T").as_str(), "\u{e9}t");
    assert_eq!(Name::of("TaBlE"), Name::of("table"));
    assert_eq!(format!("{:?}", Name::of("P")), "\"p\"");
}

#[test]
fn a_name_too_long_to_be_treated_apart_is_empty() {
    assert_eq!(Name::of("abcdefghijklmnop").as_str(), "abcdefghijklmnop");
    assert_eq!(Name::of("abcdefghijklmnopq").as_str(), "");
    assert_eq!(Name::of("my-long-custom-element").as_str(), "");
    assert!(!is_special(Name::of("my-long-custom-element"), Space::Html));
}

#[test]
fn the_sets_hold_what_whatwg_lists() {
    let name = Name::of;
    assert!(is_void(name("BR")) && is_void(name("image")) && !is_void(name("p")));
    assert_eq!(raw(name("noscript")), Some(Raw::Text));
    assert_eq!(raw(name("Title")), Some(Raw::Escapable));
    assert_eq!(raw(name("script")), Some(Raw::Script));
    assert_eq!(raw(name("plaintext")), Some(Raw::Plain));
    assert_eq!(raw(name("div")), None);
    assert!(is_special(name("div"), Space::Html) && !is_special(name("span"), Space::Html));
    assert!(is_special(name("mi"), Space::Math) && !is_special(name("mi"), Space::Svg));
    assert!(is_special(name("foreignObject"), Space::Svg));
    assert!(is_boundary(name("annotation-xml"), Space::Math));
    assert!(!is_boundary(name("div"), Space::Html));
    assert!(closes_p(name("h3")) && closes_p(name("ul")) && !closes_p(name("table")));
    assert!(ends_in_scope(name("div")) && ends_in_scope(name("select")));
    assert!(!ends_in_scope(name("p")) && !ends_in_scope(name("h1")) && !ends_in_scope(name("b")));
    assert!(is_implied(name("rtc")) && !is_implied(name("td")));
    assert!(is_head_content(name("meta")) && !is_head_content(name("div")));
    assert!(is_table_part(name("col")) && !is_table_part(name("table")));
    assert!(is_section(name("thead")) && !is_section(name("tr")));
    assert!(breaks_out(name("h6"), false) && breaks_out(name("var"), false));
    assert!(breaks_out(name("font"), true) && !breaks_out(name("font"), false));
    assert!(!breaks_out(name("g"), true));
}
