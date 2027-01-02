use super::*;

/// Each field of `written`, read within the reader's own limits, as plain
/// pairs.
fn pairs(written: &str) -> Vec<(String, String)> {
    let form = Form::read(written.as_bytes(), Limits::new()).unwrap();
    form.fields()
        .map(|(name, value)| (name.to_owned(), value.expose().clone()))
        .collect()
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

#[test]
fn a_form_is_read_as_the_url_standard_reads_one() {
    assert_eq!(
        pairs("a=1&b=two+words&c=%2F%2b%25&d"),
        [
            pair("a", "1"),
            pair("b", "two words"),
            pair("c", "/+%"),
            pair("d", ""),
        ]
    );
    // An escaped `+` is a `+`, and only a written one is a space.
    assert_eq!(pairs("a%2Bb=c%2bd+e"), [pair("a+b", "c+d e")]);
    // Nothing between two `&` is no field; a field may have an empty name.
    assert_eq!(pairs("&&a=1&&=2&"), [pair("a", "1"), pair("", "2")]);
    // A field is cut at its first `=`.
    assert_eq!(pairs("a==b=c"), [pair("a", "=b=c")]);
    // A `%` that starts no escape is itself, and no UTF-8 is U+FFFD.
    assert_eq!(
        pairs("a=%zz%4&b=%FF%C3%A9"),
        [pair("a", "%zz%4"), pair("b", "\u{fffd}\u{e9}")]
    );
    assert_eq!(pairs(""), Vec::<(String, String)>::new());
    assert_eq!(pairs("caf\u{e9}=\u{e9}"), [pair("caf\u{e9}", "\u{e9}")]);
}

#[test]
fn a_field_given_twice_is_kept_twice_and_no_one_value_is_read_of_it() {
    let form = Form::read(b"to=a&cc=b&to=c&cc=d", Limits::new()).unwrap();
    let all: Vec<String> = form.all("to").map(|value| value.expose().clone()).collect();
    assert_eq!(all, ["a", "c"]);
    assert_eq!(form.all("TO").count(), 0);
    let refused = form.get("to").unwrap_err();
    assert_eq!(
        (refused.reason(), refused.kind()),
        (FormKind::Repeated, "repeated")
    );
    assert_eq!(form.repeated(), Some("to"));
    // The first written, and not the first that is given again.
    let first = Form::read(b"a=1&b=2&c=3&c=4&b=5&a=6&a=7", Limits::new()).unwrap();
    assert_eq!(first.repeated(), Some("a"));
    assert_eq!(form.get("bcc"), Ok(None));
    let once = Form::read(b"to=a&cc=b", Limits::new()).unwrap();
    assert_eq!(once.repeated(), None);
    assert_eq!(once.get("cc").unwrap().unwrap().expose(), "b");
    assert_eq!(Form::default().repeated(), None);
    // The last name is never compared with itself.
    assert_eq!(Form::read(b"a&b", Limits::new()).unwrap().repeated(), None);
}

#[test]
fn a_form_past_its_bounds_is_refused_before_it_is_read_further() {
    let written = b"a=1&b=2&c=3";
    let exact = Limits::new().bytes(written.len()).fields(3);
    assert_eq!(Form::read(written, exact).unwrap().fields().count(), 3);
    let long = Form::read(written, exact.bytes(10)).unwrap_err();
    assert_eq!(
        (long.reason(), long.kind()),
        (FormKind::TooLong, "too_long")
    );
    let many = Form::read(written, exact.fields(2)).unwrap_err();
    assert_eq!(
        (many.reason(), many.kind()),
        (FormKind::TooMany, "too_many")
    );
    // Empty parts are no fields, and count for nothing.
    assert!(Form::read(b"&&&a=1&&&", Limits::new().fields(1)).is_ok());
    assert!(Form::read(b"", Limits::new().fields(0).bytes(0)).is_ok());
}

#[test]
fn the_limits_are_a_mebibyte_and_a_thousand_fields_unless_set() {
    let limits = Limits::new();
    assert_eq!(
        (limits.most_bytes(), limits.most_fields()),
        (1024 * 1024, 1000)
    );
    assert_eq!(Limits::default(), limits);
    let set = limits.bytes(10).fields(2);
    assert_eq!((set.most_bytes(), set.most_fields()), (10, 2));
}

#[test]
fn a_form_shows_its_names_and_no_value() {
    let form = Form::read(b"user=ada&password=hunter2", Limits::new()).unwrap();
    let shown = format!("{form:?}");
    assert!(
        shown.contains("user") && shown.contains("password"),
        "{shown}"
    );
    assert!(
        !shown.contains("ada") && !shown.contains("hunter2"),
        "{shown}"
    );
}

#[test]
fn an_error_says_its_kind_and_no_field() {
    for (kind, said) in [
        (FormKind::TooLong, "the form is longer than is read"),
        (
            FormKind::TooMany,
            "the form holds more fields than are read",
        ),
        (
            FormKind::Repeated,
            "more than one field has the name asked for, so which is meant cannot be told",
        ),
    ] {
        assert_eq!(FormError(kind).to_string(), said);
        assert_eq!(kind.to_string(), said);
    }
}
