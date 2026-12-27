use super::*;
use crate::testing::exposed;

fn parsed(text: &str) -> Vec<Link> {
    Link::parse(text).unwrap()
}

fn target(link: &Link) -> String {
    link.target().expose().to_string()
}

fn relations(link: &Link) -> Vec<&str> {
    link.relations().collect()
}

fn parameter(link: &Link, name: &str) -> Option<String> {
    exposed(link.parameter(name))
}

/// The examples of RFC 8288, section 3.5.
#[test]
fn the_rfc_s_examples_are_read_as_it_reads_them() {
    let chapter = parsed(
        r#"<http://example.com/TheBook/chapter2>; rel="previous"; title="previous chapter""#,
    );
    assert_eq!(chapter.len(), 1);
    assert_eq!(target(&chapter[0]), "http://example.com/TheBook/chapter2");
    assert_eq!(relations(&chapter[0]), ["previous"]);
    assert_eq!(
        parameter(&chapter[0], "title").as_deref(),
        Some("previous chapter")
    );

    let root = parsed(r#"</>; rel="http://example.net/foo""#);
    assert_eq!(target(&root[0]), "/");
    assert!(root[0].is("http://example.net/foo"));

    let terms = parsed(r##"</terms>; rel="copyright"; anchor="#foo""##);
    assert_eq!(relations(&terms[0]), ["copyright"]);
    assert_eq!(parameter(&terms[0], "anchor").as_deref(), Some("#foo"));

    let book = parsed(
        "</TheBook/chapter2>;\n rel=\"previous\"; title*=UTF-8'de'letztes%20Kapitel,\n \
         </TheBook/chapter4>;\n rel=\"next\"; title*=UTF-8'de'n%c3%a4chstes%20Kapitel"
            .replace('\n', "")
            .as_str(),
    );
    assert_eq!(book.len(), 2);
    assert_eq!(target(&book[1]), "/TheBook/chapter4");
    assert!(book[0].is("previous") && book[1].is("next"));
    assert_eq!(
        parameter(&book[1], "title*").as_deref(),
        Some("UTF-8'de'n%c3%a4chstes%20Kapitel")
    );

    let start = parsed(r#"<http://example.org/>; rel="start http://example.net/relation/other""#);
    assert_eq!(
        relations(&start[0]),
        ["start", "http://example.net/relation/other"]
    );
}

/// RFC 8594, section 3, and RFC 9745, section 3.
#[test]
fn a_deprecation_and_a_sunset_are_found_by_their_relation() {
    let links = parsed(
        r#"<https://developer.example.com/deprecation>; rel="deprecation"; type="text/html", <https://example.net/sunset>;rel="sunset";type="text/html""#,
    );
    let deprecation = links.iter().find(|link| link.is("Deprecation")).unwrap();
    assert_eq!(
        target(deprecation),
        "https://developer.example.com/deprecation"
    );
    assert_eq!(parameter(deprecation, "TYPE").as_deref(), Some("text/html"));
    let sunset = links.iter().find(|link| link.is("sunset")).unwrap();
    assert_eq!(target(sunset), "https://example.net/sunset");
    assert!(!sunset.is("deprecation"));
}

#[test]
fn a_parameter_is_read_bare_quoted_escaped_or_without_a_value() {
    let link = &parsed(
        r#"<https://api.example/items?page=2>  ;	rel = next ; title="a \"b\", c; d\\" ;crossorigin; HrefLang=nl"#,
    )[0];
    assert_eq!(relations(link), ["next"]);
    assert_eq!(parameter(link, "title").as_deref(), Some(r#"a "b", c; d\"#));
    assert_eq!(parameter(link, "crossorigin").as_deref(), Some(""));
    assert_eq!(parameter(link, "hreflang").as_deref(), Some("nl"));
    assert_eq!(parameter(link, "media"), None);
    let names: Vec<&str> = link.parameters().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["rel", "title", "crossorigin", "hreflang"]);
}

/// RFC 8288, section 3.3: a `rel` after the first is ignored.
#[test]
fn only_the_first_rel_names_relations_and_a_link_may_have_none() {
    let link = &parsed(r#"</a>; rel="next  last"; rel="prev""#)[0];
    assert_eq!(relations(link), ["next", "last"]);
    assert!(link.is("LAST") && !link.is("prev") && !link.is("next last"));
    assert_eq!(parameter(link, "rel").as_deref(), Some("next  last"));
    for bare in ["</a>", "</a>; rel", "</a>; rel=\"\"", "</a>; type=x"] {
        assert_eq!(parsed(bare)[0].relations().count(), 0, "{bare}");
    }
}

#[test]
fn links_are_separated_by_commas_that_stand_outside_a_target_and_a_quote() {
    let links = parsed(r#"</a,b>; title="x, y", , </c>;rel=next,"#);
    let targets: Vec<String> = links.iter().map(target).collect();
    assert_eq!(targets, ["/a,b", "/c"]);
    for empty in ["", " \t", ",", " , ,"] {
        assert_eq!(parsed(empty), Vec::new(), "{empty:?}");
    }
    assert_eq!(target(&parsed("<>")[0]), "");
    // White space may stand on either side of a parameter's `=`, and a
    // quoted string after it still holds its commas.
    let spaced = parsed("</a>; title \t= \t\"x, y\", </b>");
    let targets: Vec<String> = spaced.iter().map(target).collect();
    assert_eq!(targets, ["/a", "/b"]);
    assert_eq!(parameter(&spaced[0], "title").as_deref(), Some("x, y"));
}

/// Each element is the text up to its comma, and the last is the text left;
/// the elements end there. Asked for more than there are, they give no more.
#[test]
fn a_field_is_split_into_its_elements_and_no_more() {
    let split: Vec<&str> = elements("</a>, </b>;x=\",\"").take(4).collect();
    assert_eq!(split, ["</a>", " </b>;x=\",\""]);
    assert_eq!(elements("").take(2).collect::<Vec<_>>(), [""]);
}

#[test]
fn what_rfc_8288_does_not_write_is_refused() {
    for malformed in [
        "https://api.example/",
        "<https://api.example/",
        "<https://api.example/> rel=next",
        "</a> </b>",
        "</a>;",
        "</a>; =x",
        "</a>; rel=",
        "</a>; rel=\"next",
        "</a>; title=\"x\\",
        "</a>; rel=\"next\"x",
        "</a>; rel=@",
        "</a>; title=\"a\u{1}b\"",
        "</a>; title=\"a\\\u{7f}b\"",
        "</a b>",
        "</a<b>",
        "</a\u{1}>",
        "</a>; rel=next; <b>",
    ] {
        assert_eq!(
            Link::parse(malformed),
            Err(LinkError::Malformed),
            "{malformed:?}"
        );
    }
    let tabbed = &parsed("</a>; title=\"a\tb\"")[0];
    assert_eq!(parameter(tabbed, "title").as_deref(), Some("a\tb"));
}

#[test]
fn a_field_is_read_up_to_its_bounds_and_no_further() {
    let padded = |length: usize| format!("</a>{}", " ".repeat(length - 4));
    assert_eq!(parsed(&padded(MOST_BYTES)).len(), 1);
    assert_eq!(
        Link::parse(&padded(MOST_BYTES + 1)),
        Err(LinkError::TooLong)
    );

    let listed = |count: usize| vec!["</a>"; count].join(",");
    assert_eq!(parsed(&listed(MOST_LINKS)).len(), MOST_LINKS);
    assert_eq!(
        Link::parse(&listed(MOST_LINKS + 1)),
        Err(LinkError::TooMany)
    );

    let described = |count: usize| format!("</a>{}", ";x".repeat(count));
    assert_eq!(
        parsed(&described(MOST_PARAMETERS))[0].parameters().count(),
        MOST_PARAMETERS
    );
    assert_eq!(
        Link::parse(&described(MOST_PARAMETERS + 1)),
        Err(LinkError::TooMany)
    );
}

#[test]
fn a_target_and_a_parameter_that_may_be_signed_are_held_as_secrets() {
    let link = &parsed(
        r#"<https://cdn.example/x?sig=abc>; rel=next; anchor="https://cdn.example/y?sig=abc"; type="text/html"; ext=abc"#,
    )[0];
    let debugged = format!("{link:?}");
    assert!(!debugged.contains("sig=abc"), "{debugged}");
    assert!(!debugged.contains("=abc"), "{debugged}");
    assert!(debugged.contains("text/html"), "{debugged}");
    assert!(debugged.contains("next"), "{debugged}");
    assert!(
        debugged.starts_with("Link { target: \"[REDACTED]\""),
        "{debugged}"
    );
    for (name, shown) in [
        ("rel", true),
        ("type", true),
        ("anchor", false),
        ("ext", false),
    ] {
        assert_eq!(
            link.parameter(name).unwrap().redacted() != "[REDACTED]",
            shown,
            "{name}"
        );
    }
    for name in ["hreflang", "media", "rev", "title", "title*"] {
        let link = &parsed(&format!("</a>; {name}=x"))[0];
        assert_eq!(link.parameter(name).unwrap().redacted(), "x", "{name}");
    }
    assert_eq!(link.target().redacted(), "[REDACTED]");
}

#[test]
fn each_error_reads_as_a_sentence_without_the_field() {
    for (error, kind, said) in [
        (
            LinkError::TooLong,
            "too_long",
            "its links are longer than are read",
        ),
        (
            LinkError::TooMany,
            "too_many",
            "it has more links, or parameters on a link, than are read",
        ),
        (
            LinkError::Malformed,
            "malformed",
            "its links are not written as RFC 8288 says",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert_eq!(error.kind(), kind);
    }
}

fn lenient(text: &str) -> Vec<String> {
    Link::parse_lenient(text)
        .unwrap()
        .iter()
        .map(target)
        .collect()
}

#[test]
fn leniently_a_link_that_cannot_be_read_is_passed_over_and_the_rest_are_read() {
    for (text, read) in [
        // A target with a space in it, which strictly refuses the field.
        ("</a b>; rel=prev, </c>; rel=next", vec!["/c"]),
        // Two links with no comma between them are one element.
        ("</a> </b>, </c>", vec!["/c"]),
        ("</a>, nowhere, </c>", vec!["/a", "/c"]),
        ("</a>; =x, </c>; rel=next", vec!["/c"]),
        ("</a>; rel=next x, </c>", vec!["/c"]),
        ("</a<b>; rel=next, </c>", vec!["/c"]),
        // A comma in a target or a quoted string is a part of it.
        ("<a b,c>; rel=x, </d>", vec!["/d"]),
        (r#"</a>; title="x, y" z, </d>"#, vec!["/d"]),
        (r#"</a>; title="x\", y" z, </d>"#, vec!["/d"]),
        ("</a>; title=\"\u{1}, y\", </d>", vec!["/d"]),
        // A target runs to its first `>`, and one left open to the end, all
        // that follows it passed over.
        ("</a, </b>, </c>", vec!["/c"]),
        ("</a, </b, </c", vec![]),
        (r#"</a>; title="x, </b>"#, vec![]),
        (r#"</a>; title="x\"#, vec![]),
        ("</a>, </b", vec!["/a"]),
        // A stray `>` outside a target is no part of one.
        ("</a>>, </c>", vec!["/c"]),
        // A `<` opens a target only where a link starts, and a `"` a quoted
        // string only where a named parameter's value starts.
        ("</a>; rel=<x, </b>; rel=next", vec!["/b"]),
        ("</a>; rel=ne\"xt, </b>; rel=next", vec!["/b"]),
        ("a<b, </c>; rel=next", vec!["/c"]),
        ("</a>; =\", </b>; rel=next", vec!["/b"]),
        ("</a>; rel x=\", </b>", vec!["/b"]),
        ("</a> =\", </b>", vec!["/b"]),
        ("</a>; rel = \t\"x, y\" z, </b>", vec!["/b"]),
        (" \t<a b, c>, </d>", vec!["/d"]),
        ("", vec![]),
        (" , ,</a>,", vec!["/a"]),
    ] {
        assert_eq!(lenient(text), read, "{text:?}");
    }
    let read = Link::parse_lenient(r#"</a b>, </c>; rel="next last"; title="the end""#).unwrap();
    assert!(read[0].is("last"));
    assert_eq!(parameter(&read[0], "title").as_deref(), Some("the end"));
}

#[test]
fn leniently_a_link_past_the_parameters_read_is_passed_over() {
    let described = format!("</a>{}, </b>", ";x".repeat(MOST_PARAMETERS + 1));
    assert_eq!(lenient(&described), ["/b"]);
}

/// Only a link that can be read counts toward [`MOST_LINKS`], and the bytes
/// are held as a strict reading holds them.
#[test]
fn leniently_the_bounds_are_the_same() {
    let listed = vec!["</a>"; MOST_LINKS].join(",");
    assert_eq!(lenient(&format!("{listed},x")).len(), MOST_LINKS);
    assert_eq!(
        Link::parse_lenient(&format!("{listed},</b>")),
        Err(LinkError::TooMany)
    );
    assert_eq!(Link::parse(&format!("{listed},x")), Err(LinkError::TooMany));
    let padded = format!("</a>{}", " ".repeat(MOST_BYTES - 3));
    assert_eq!(Link::parse_lenient(&padded), Err(LinkError::TooLong));
}

fn written(text: &str) -> Vec<String> {
    Link::parse_as_written(text)
        .unwrap()
        .iter()
        .map(|link| link.target_unchecked().expose().to_string())
        .collect()
}

#[test]
fn as_written_a_target_is_kept_unchecked_and_what_is_no_link_passed_over() {
    for (text, read) in [
        ("</a b>; rel=next, </c>", vec!["/a b", "/c"]),
        ("<a<b>, <\u{1}>, <>", vec!["a<b", "\u{1}", ""]),
        // A comma in a target is a part of it, as in every reading.
        ("<a b,c>; rel=x, </d>", vec!["a b,c", "/d"]),
        ("</a, </b>, </c>", vec!["/a, </b", "/c"]),
        // What is not `<target>` and its parameters is passed over.
        (
            "nowhere, </a> </b>, </c>; =x, </d>; rel=next x, </e>",
            vec!["/e"],
        ),
        ("</a>; rel=<x, </b>; rel=ne\"xt, </c>", vec!["/c"]),
        ("</a>; title=\"x, y\" z, </d>", vec!["/d"]),
        ("</a>; title=\"\u{1}\", </d>", vec!["/d"]),
        ("</a, </b, </c", vec![]),
        ("</a>; title=\"x\\", vec![]),
        ("</a>, </b", vec!["/a"]),
        ("", vec![]),
        (" , ,</a>,", vec!["/a"]),
    ] {
        assert_eq!(written(text), read, "{text:?}");
    }
    let described = format!("</a>{}, </b>", ";x".repeat(MOST_PARAMETERS + 1));
    assert_eq!(written(&described), ["/b"]);
}

#[test]
fn as_written_a_link_s_parameters_and_relations_are_read_as_any_link_s() {
    let read = Link::parse_as_written(
        r#"</a b>; REL="Next  last"; rel=prev; Title="the \"end\""; anchor=x"#,
    )
    .unwrap();
    let link = &read[0];
    assert_eq!(link.relations().collect::<Vec<_>>(), ["Next", "last"]);
    assert!(link.is("next") && link.is("LAST") && !link.is("prev"));
    assert_eq!(
        link.parameter("TITLE")
            .map(|value| value.expose().to_string())
            .as_deref(),
        Some(r#"the "end""#)
    );
    let names: Vec<&str> = link.parameters().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["rel", "rel", "title", "anchor"]);
    let debugged = format!("{link:?}");
    assert!(!debugged.contains("/a b"), "{debugged}");
    assert_eq!(link.target_unchecked().redacted(), "[REDACTED]");
    assert_eq!(link.parameter("anchor").unwrap().redacted(), "[REDACTED]");
}

/// The bounds are those of a lenient reading: the bytes, and the links that
/// can be read.
#[test]
fn as_written_the_bounds_are_the_same() {
    let listed = vec!["<a b>"; MOST_LINKS].join(",");
    assert_eq!(written(&format!("{listed},x")).len(), MOST_LINKS);
    assert_eq!(
        Link::parse_as_written(&format!("{listed},<b>")),
        Err(LinkError::TooMany)
    );
    let padded = format!("</a>{}", " ".repeat(MOST_BYTES - 3));
    assert_eq!(Link::parse_as_written(&padded), Err(LinkError::TooLong));
}
