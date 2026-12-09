use super::*;

fn read(text: &str) -> MediaType {
    MediaType::parse(text).unwrap()
}

#[test]
fn a_media_type_is_its_essence_in_lower_case_and_its_parameters_as_written() {
    let media = read("  Application/VND.Api+JSON ; Charset=\"UTF-8\";version=2  ");
    assert_eq!(media.essence(), "application/vnd.api+json");
    assert_eq!(media.kind(), "application");
    assert_eq!(media.subtype(), "vnd.api+json");
    assert_eq!(media.suffix(), Some("json"));
    assert_eq!(media.parameter("CHARSET"), Some("UTF-8"));
    assert_eq!(media.parameter("version"), Some("2"));
    assert_eq!(media.parameter("boundary"), None);
    assert_eq!(
        media.parameters().cloned().collect::<Vec<_>>(),
        [
            ("charset".to_owned(), "UTF-8".to_owned()),
            ("version".to_owned(), "2".to_owned())
        ]
    );
    assert_eq!(
        media.to_string(),
        "application/vnd.api+json; charset=UTF-8; version=2"
    );
}

#[test]
fn json_and_xml_are_told_by_their_names_and_their_suffixes() {
    for json in [
        JSON,
        PROBLEM,
        "application/ld+json",
        "APPLICATION/JSON; charset=utf-8",
    ] {
        assert!(read(json).is_json(), "{json}");
        assert!(!read(json).is_xml(), "{json}");
    }
    for xml in [XML, "text/xml", "application/atom+xml", "image/svg+xml"] {
        assert!(read(xml).is_xml(), "{xml}");
        assert!(!read(xml).is_json(), "{xml}");
    }
    for neither in [
        TEXT,
        HTML,
        FORM,
        OCTET_STREAM,
        "text/json",
        "application/json+zip",
        "a/b+",
    ] {
        let media = read(neither);
        assert!(!media.is_json() && !media.is_xml(), "{neither}");
    }
    assert_eq!(read("a/b+").suffix(), None);
    assert_eq!(read("a/b+c+zip").suffix(), Some("zip"));
    assert_eq!(read(TEXT).suffix(), None);
}

#[test]
fn a_value_that_is_no_token_is_written_quoted_with_its_escapes() {
    let media = read(r#"multipart/form-data; boundary="a b\"c\\d"; empty="""#);
    assert_eq!(media.parameter("boundary"), Some(r#"a b"c\d"#));
    assert_eq!(media.parameter("empty"), Some(""));
    assert_eq!(
        media.to_string(),
        r#"multipart/form-data; boundary="a b\"c\\d"; empty="""#
    );
}

#[test]
fn an_empty_parameter_is_read_past() {
    let media = read("text/plain;;  ; charset=utf-8;");
    assert_eq!(media.parameter("charset"), Some("utf-8"));
    assert_eq!(read("text/plain;").parameters().count(), 0);
}

#[test]
fn a_text_not_wholly_in_the_grammar_is_no_media_type() {
    for refused in [
        "",
        "   ",
        "text",
        "text/",
        "/plain",
        "text /plain",
        "text/ plain",
        "text/plain charset=utf-8",
        "text/plain; charset",
        "text/plain; charset=",
        "text/plain; charset =utf-8",
        "text/plain; charset= utf-8",
        "text/plain; charset=\"utf-8",
        "text/plain; charset=utf 8",
        "text/plain, text/html",
        "tëxt/plain",
        "text/plain; a=\"\u{1}\"",
    ] {
        assert_eq!(MediaType::parse(refused), None, "{refused:?}");
    }
}

#[test]
fn every_bound_is_held_to() {
    let name = "a".repeat(MOST_NAME_BYTES);
    assert!(MediaType::parse(&format!("{name}/{name}")).is_some());
    assert_eq!(MediaType::parse(&format!("{name}a/b")), None);
    assert_eq!(MediaType::parse(&format!("a/{name}a")), None);
    let most = (0..MOST_PARAMETERS)
        .map(|at| format!("; p{at}=v"))
        .collect::<Vec<_>>()
        .concat();
    assert!(MediaType::parse(&format!("a/b{most}")).is_some());
    assert_eq!(MediaType::parse(&format!("a/b{most}; one=more")), None);
    let long = format!("a/b; p=\"{}\"", "v".repeat(MOST_BYTES - 9));
    assert_eq!(long.len(), MOST_BYTES);
    assert!(MediaType::parse(&long).is_some());
    assert_eq!(MediaType::parse(&format!("{long} ")), None);
}

#[test]
fn a_response_says_what_its_body_is_by_its_content_type() {
    use crate::{Headers, Response};
    let typed = |value: &str| Response::new(200, Headers::received([("Content-Type", value)]), "");
    assert_eq!(
        typed("application/problem+json")
            .media_type(MediaReading::Strict)
            .map(|media| media.is_json()),
        Some(true)
    );
    assert_eq!(typed("not a type").media_type(MediaReading::Strict), None);
    assert_eq!(
        Response::new(200, Headers::new(), "").media_type(MediaReading::Strict),
        None
    );
    let bare = typed("application/json; charset");
    assert_eq!(bare.media_type(MediaReading::Strict), None);
    assert_eq!(
        bare.media_type(MediaReading::Lenient)
            .map(|media| media.essence().to_owned()),
        Some("application/json".to_owned())
    );
}

#[test]
fn a_lenient_reading_takes_a_parameter_no_grammar_reads() {
    let lenient = |text: &str| MediaType::read(text, MediaReading::Lenient);
    let profiled = "application/ld+json; Profile=https://www.w3.org/ns/activitystreams";
    assert_eq!(MediaType::parse(profiled), None);
    let read = lenient(profiled).expect("read leniently");
    assert_eq!(
        read.parameter("profile"),
        Some("https://www.w3.org/ns/activitystreams")
    );
    assert_eq!(
        read.to_string(),
        "application/ld+json; profile=\"https://www.w3.org/ns/activitystreams\""
    );
    let spoken = |text: &str| lenient(text).map(|media| media.to_string());
    assert_eq!(spoken("text/plain; charset").as_deref(), Some("text/plain"));
    assert_eq!(
        spoken("text/plain; charset ; a=b").as_deref(),
        Some("text/plain; a=b")
    );
    assert_eq!(
        spoken("text/plain; charset =  utf-8 ").as_deref(),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(
        spoken("text/plain; charset=").as_deref(),
        Some("text/plain; charset=\"\"")
    );
    assert_eq!(
        spoken("*/*;q=0.5 junk").as_deref(),
        Some("*/*; q=\"0.5 junk\"")
    );
    assert_eq!(spoken("a/b; c=\"d\"").as_deref(), Some("a/b; c=d"));
    for refused in [
        "",
        "text",
        "text/",
        "text/ plain",
        "té/x",
        "a/b; c=d\"e",
        "a/b; c=\"d",
        "a/b; c=\"d\"e",
        "a/b; =c",
        "a/b; c=é",
        "a/b; c=d\u{7f}",
        "a/b c",
    ] {
        assert_eq!(lenient(refused), None, "{refused}");
    }
    let many = format!("a/b{}", "; p=v".repeat(MOST_PARAMETERS + 1));
    assert_eq!(lenient(&many), None);
    assert_eq!(MediaReading::default(), MediaReading::Strict);
}
