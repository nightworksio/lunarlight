use std::collections::BTreeMap;

use lunarlight_http::multipart::Limits as MultipartLimits;
use serde::Deserialize;

use super::*;
use crate::pipeline::Limits;
use crate::testing::incoming;

/// What it means that a form was refused.
const UNDONE: &str = "The request was not acted on.";

/// What a form's request says its body is.
const FORM: &str = "application/x-www-form-urlencoded";

/// What a request of a form in parts, told apart by `b`, says its body is.
const PARTS: &str = "multipart/form-data; boundary=b";

/// What a `Form<T>` takes from a form of `body`.
fn read<T: DeserializeOwned>(body: &str) -> Result<T, Refusal> {
    let incoming = incoming(&[FORM], body.as_bytes(), Limits::new());
    Form::extract(&incoming, &Arc::new(())).map(|Form(read)| read)
}

/// The form's own refusal `refused` holds, where it holds one.
fn form_refused<T>(refused: Result<T, Refusal>) -> Option<FormRefused> {
    match refused {
        Err(Refusal::Feature { refused }) => refused.refused::<FormRefused>().copied(),
        _ => None,
    }
}

/// What a form of `body` that is no `T` is refused with.
fn unfit<T: DeserializeOwned>(body: &str) -> Option<FormRefused> {
    form_refused(read::<T>(body))
}

/// The refusal of a form that is not its type at `field`, or at no field
/// the type names.
const fn at(field: Option<&'static str>) -> FormRefused {
    FormRefused::Unfit { field }
}

/// How a note is to be shown.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Shown {
    Public,
    Private,
}

/// A count under a name of its own.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Count(u32);

/// A note, as the tests' forms post one.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Note {
    text: String,
    count: Count,
    shown: Shown,
    #[serde(default)]
    pinned: bool,
    after: Option<i64>,
    #[serde(default)]
    tag: Vec<String>,
}

/// Fields under a name of their own.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Wrapped(BTreeMap<String, String>);

/// A pair under a name of its own.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Pair(u8, u8);

/// One number of each kind a form's value is read as.
#[derive(Debug, Deserialize, PartialEq)]
struct Numbers {
    a: i8,
    b: i16,
    c: i32,
    d: i64,
    e: i128,
    f: u8,
    g: u16,
    h: u32,
    i: u64,
    j: u128,
    k: f32,
    l: f64,
    m: char,
    n: (u8, u8),
}

#[test]
fn a_form_is_read_as_the_type() {
    let note: Note =
        read("text=a+b%26c&count=2&shown=private&tag=x&tag=y&other=1&other=2").unwrap();
    assert_eq!(
        note,
        Note {
            text: "a b&c".to_owned(),
            count: Count(2),
            shown: Shown::Private,
            pinned: false,
            after: None,
            tag: vec!["x".to_owned(), "y".to_owned()],
        }
    );
    let note: Note = read("pinned=on&after=-7&shown=public&count=0&text=").unwrap();
    assert_eq!(
        (note.pinned, note.after, note.shown),
        (true, Some(-7), Shown::Public)
    );
    assert_eq!((note.text.as_str(), note.tag.len()), ("", 0));
    for (sent, pinned) in [("true", true), ("false", false), ("on", true)] {
        let note: Note = read(&format!("text=a&count=1&shown=public&pinned={sent}")).unwrap();
        assert_eq!(note.pinned, pinned, "{sent}");
    }
    // A field left blank is none, and one that holds a value is it.
    let blank: Note = read("text=a&count=1&shown=public&after=").unwrap();
    assert_eq!(blank.after, None);
    let named: BTreeMap<String, String> = read("b=2&a=1").unwrap();
    assert_eq!(
        named.into_iter().collect::<Vec<_>>(),
        [
            ("a".to_owned(), "1".to_owned()),
            ("b".to_owned(), "2".to_owned())
        ]
    );
    let empty: BTreeMap<String, String> = read("").unwrap();
    assert_eq!(empty, BTreeMap::new());
}

#[test]
fn each_kind_of_number_is_read_from_its_digits() {
    let numbers: Numbers = read(
        "a=-128&b=-32768&c=-2147483648&d=-9223372036854775808\
         &e=-170141183460469231731687303715884105728&f=255&g=65535&h=4294967295\
         &i=18446744073709551615&j=340282366920938463463374607431768211455\
         &k=1.5&l=-2.25e3&m=%C3%A9&n=1&n=2",
    )
    .unwrap();
    assert_eq!(
        numbers,
        Numbers {
            a: i8::MIN,
            b: i16::MIN,
            c: i32::MIN,
            d: i64::MIN,
            e: i128::MIN,
            f: u8::MAX,
            g: u16::MAX,
            h: u32::MAX,
            i: u64::MAX,
            j: u128::MAX,
            k: 1.5,
            l: -2250.0,
            m: 'é',
            n: (1, 2),
        }
    );
}

#[test]
fn fields_that_are_not_the_type_are_refused_at_the_field_the_type_names() {
    let whole = "text=a&count=1&shown=public";
    assert!(read::<Note>(whole).is_ok());
    for (body, field) in [
        ("count=1&shown=public", "text"),
        ("text=a&shown=public", "count"),
        ("text=a&count=1", "shown"),
        ("text=a&text=b&count=1&shown=public", "text"),
        ("text=a&count=1&count=1&shown=public", "count"),
        ("text=a&count=x&shown=public", "count"),
        ("text=a&count=&shown=public", "count"),
        ("text=a&count=-1&shown=public", "count"),
        ("text=a&count=4294967296&shown=public", "count"),
        ("text=a&count=1&shown=Public", "shown"),
        ("text=a&count=1&shown=public&shown=private", "shown"),
        ("text=a&count=1&shown=public&pinned=yes", "pinned"),
        ("text=a&count=1&shown=public&pinned=", "pinned"),
        ("text=a&count=1&shown=public&pinned=on&pinned=on", "pinned"),
        ("text=a&count=1&shown=public&after=soon", "after"),
        ("text=a&count=1&shown=public&after=1&after=2", "after"),
        ("text=a&count=1&shown=public&after=&after=", "after"),
    ] {
        assert_eq!(unfit::<Note>(body), Some(at(Some(field))), "{body}");
    }
    let numbers = "a=1&b=1&c=1&d=1&e=1&f=1&g=1&h=1&i=1&j=1&k=1&l=1&m=x&n=1&n=2";
    assert!(read::<Numbers>(numbers).is_ok());
    for (field, value) in [
        ("a", "128"),
        ("f", "256"),
        ("f", "-1"),
        ("j", "1.0"),
        ("k", "NaN"),
        ("k", "inf"),
        ("k", "1e39"),
        ("k", "x"),
        ("l", "NaN"),
        ("l", "-inf"),
        ("l", "1e309"),
        ("l", ""),
        ("m", "xy"),
        ("n", "3"),
    ] {
        let body = numbers.replace(&format!("{field}=1"), &format!("{field}={value}"));
        let body = body.replace("m=x", if field == "m" { "m=xy" } else { "m=x" });
        let body = if field == "n" {
            format!("{body}&n={value}")
        } else {
            body
        };
        assert_eq!(
            unfit::<Numbers>(&body),
            Some(at(Some(field))),
            "{field}={value}"
        );
    }
    // A tuple is as many values as it has members.
    assert_eq!(
        unfit::<Numbers>(&numbers.replace("&n=2", "")),
        Some(at(Some("n")))
    );
    let pair = |body: &str| read::<BTreeMap<String, Pair>>(body).map(|read| read.len());
    assert_eq!(pair("p=1&p=2"), Ok(1));
    assert_eq!(unfit::<BTreeMap<String, Pair>>("p=1"), Some(at(None)));
    assert_eq!(
        unfit::<BTreeMap<String, Pair>>("p=1&p=2&p=3"),
        Some(at(None))
    );
}

#[test]
fn a_field_the_type_does_not_name_is_refused_by_no_name() {
    // A map has no names of its own, so a value that is not its kind is
    // refused without one: the name is the request's.
    assert_eq!(unfit::<BTreeMap<String, u8>>("hunter2=x"), Some(at(None)));
    assert!(read::<BTreeMap<String, u8>>("a=1").is_ok());
    // A form is names and values, and reads as nothing without names.
    assert_eq!(unfit::<Vec<String>>("a=1"), Some(at(None)));
    assert_eq!(unfit::<String>("a=1"), Some(at(None)));
    assert_eq!(
        unfit::<Option<Note>>("text=a&count=1&shown=public"),
        Some(at(None))
    );
    // A type under a name of its own reads as what it holds.
    assert_eq!(read::<Wrapped>("a=1").map(|wrapped| wrapped.0.len()), Ok(1));
}

#[test]
fn a_body_is_read_as_a_form_only_where_it_is_said_to_be_one() {
    let refused = |types: &[&str]| {
        let incoming = incoming(types, b"a=1", Limits::new());
        Form::<BTreeMap<String, String>>::extract(&incoming, &Arc::new(())).err()
    };
    let media = Some(Refusal::Media { expected: FORM });
    assert_eq!(media::FORM, FORM);
    assert_eq!(refused(&[FORM]), None);
    assert_eq!(
        refused(&["Application/X-WWW-Form-Urlencoded; charset=utf-8"]),
        None
    );
    assert_eq!(refused(&[]), media);
    assert_eq!(refused(&[FORM, FORM]), media);
    assert_eq!(refused(&["text/plain"]), media);
    assert_eq!(refused(&["application/json"]), media);
    assert_eq!(refused(&["not a type"]), media);
    assert_eq!(refused(&[PARTS]), media);
}

#[test]
fn a_body_that_does_not_decode_to_text_is_no_form() {
    type Named = BTreeMap<String, String>;
    let read = |body: &[u8]| {
        let incoming = incoming(&[FORM], body, Limits::new());
        form_refused(Form::<Named>::extract(&incoming, &Arc::new(())))
    };
    assert_eq!(read(b"a=1+2%20"), None);
    for body in [&b"a=%zz"[..], b"a=%", b"a=%FF", b"a=\xff", b"%C3=1"] {
        assert_eq!(read(body), Some(FormRefused::Undecoded), "{body:?}");
    }
}

#[test]
fn a_form_past_the_readers_bounds_is_refused_before_it_is_decoded() {
    type Named = BTreeMap<String, String>;
    let kind = |body: &str| match form_refused(read::<Named>(body)) {
        Some(FormRefused::Unread { fault }) => Some(fault.kind()),
        _ => None,
    };
    let fields = |count: usize| vec!["a=1"; count].join("&");
    let most = FormLimits::new();
    assert_eq!(kind(&fields(most.most_fields())), None);
    assert_eq!(kind(&fields(most.most_fields() + 1)), Some("too_many"));
    assert_eq!(kind(&"a".repeat(most.most_bytes())), None);
    assert_eq!(kind(&"a".repeat(most.most_bytes() + 1)), Some("too_long"));
    // The bound is said first, whatever else is wrong with the body.
    let undecoded = format!("%zz{}", "a".repeat(most.most_bytes()));
    assert_eq!(kind(&undecoded), Some("too_long"));
}

#[test]
fn each_refusal_of_a_form_has_its_kind_its_status_and_its_sentence() {
    let too_long = Read::read(b"ab", FormLimits::new().bytes(1)).unwrap_err();
    let too_many = Read::read(b"a&b", FormLimits::new().fields(1)).unwrap_err();
    let body = "The request's body is not a form the application reads.";
    let fields = "The request's form does not have the fields the application reads.";
    for (refused, kind, status, sentence, what) in [
        (
            FormRefused::Undecoded,
            "form",
            400,
            "the body is not a form whose names and values decode to text".to_owned(),
            body,
        ),
        (
            FormRefused::Unread { fault: too_long },
            "form",
            413,
            format!("the body is not a form the application reads: {too_long}"),
            body,
        ),
        (
            FormRefused::Unread { fault: too_many },
            "form",
            400,
            format!("the body is not a form the application reads: {too_many}"),
            body,
        ),
        (
            FormRefused::Unfit {
                field: Some("count"),
            },
            "form_unfit",
            422,
            "the form's fields are not the ones the handler reads, at `count`".to_owned(),
            fields,
        ),
        (
            FormRefused::Unfit { field: None },
            "form_unfit",
            422,
            "the form's fields are not the ones the handler reads".to_owned(),
            fields,
        ),
    ] {
        assert_eq!((refused.kind(), refused.status().as_u16()), (kind, status));
        assert_eq!(refused.to_string(), sentence);
        let refusal = Refusal::from(refused);
        assert_eq!((refusal.kind(), refusal.status().as_u16()), (kind, status));
        assert_eq!(refusal.to_string(), sentence);
        let Refusal::Feature { refused: feature } = refusal else {
            panic!("a form's refusal is a feature's");
        };
        assert_eq!(feature.refused::<FormRefused>(), Some(&refused));
        let [said, means, todo] = feature.explanation();
        assert_eq!((said, means), (what, UNDONE));
        assert!(todo.starts_with("Send the "), "{todo}");
        assert_eq!(
            todo.contains("each once and of its kind"),
            kind == "form_unfit"
        );
    }
}

#[test]
fn a_form_shows_the_type_it_holds_alone() {
    let shown = format!("{:?}", Form("hunter2".to_owned()));
    assert_eq!(shown, "Form(alloc::string::String)");
    assert_eq!(
        fields::Unfit(Some("a")).to_string(),
        "the form's fields are not the ones read"
    );
}

/// One part named `name` that holds `content`, after the line of `b`.
fn part(name: &str, content: &str) -> String {
    format!("--b\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{content}\r\n")
}

/// What a `Multipart` takes from a request said to be of `types`, of
/// `body`, within `limits`.
fn parts(types: &[&str], body: &str, limits: MultipartLimits) -> Result<Multipart, Refusal> {
    let limits = Limits::new().multipart(limits);
    Multipart::extract(&incoming(types, body.as_bytes(), limits), &Arc::new(()))
}

/// The refusal of a form in parts `refused` holds, where it holds one.
fn parts_refused(refused: Result<Multipart, Refusal>) -> Option<MultipartRefused> {
    match refused {
        Err(Refusal::Feature { refused }) => refused.refused::<MultipartRefused>().copied(),
        _ => None,
    }
}

#[test]
fn a_form_in_parts_is_read_between_the_lines_of_its_boundary() {
    let body = format!("{}{}--b--\r\n", part("a", "one"), part("b", "two"));
    let Multipart(form) = parts(&[PARTS], &body, MultipartLimits::new()).unwrap();
    let read: Vec<_> = form
        .parts()
        .iter()
        .map(|part| (part.name(), part.text()))
        .collect();
    assert_eq!(read, [("a", Some("one")), ("b", Some("two"))]);
    let quoted = "Multipart/Form-Data; charset=utf-8; boundary=\"b\"";
    assert!(parts(&[quoted], &body, MultipartLimits::new()).is_ok());
}

#[test]
fn a_body_is_read_in_parts_only_where_it_is_said_to_be_a_form_in_parts() {
    let body = format!("{}--b--", part("a", "one"));
    let refused = |types: &[&str]| parts(types, &body, MultipartLimits::new()).err();
    let media = Some(Refusal::Media {
        expected: "multipart/form-data",
    });
    assert_eq!(refused(&[PARTS]), None);
    assert_eq!(refused(&[]), media);
    assert_eq!(refused(&[PARTS, PARTS]), media);
    assert_eq!(refused(&["multipart/mixed; boundary=b"]), media);
    assert_eq!(refused(&[FORM]), media);
    for unbounded in [
        "multipart/form-data",
        "multipart/form-data; charset=utf-8",
        "multipart/form-data; boundary=b; boundary=b",
        "multipart/form-data; boundary=\"a*b\"",
    ] {
        let refused = parts_refused(parts(&[unbounded], &body, MultipartLimits::new()));
        assert_eq!(refused, Some(MultipartRefused::Unbounded), "{unbounded}");
    }
}

#[test]
fn a_form_in_parts_is_read_within_the_applications_limits() {
    let body = format!("{}{}--b--", part("a", "one"), part("b", "three"));
    let read = |limits| match parts_refused(parts(&[PARTS], &body, limits)) {
        Some(MultipartRefused::Unread { fault }) => Some((fault.kind(), fault.part())),
        Some(MultipartRefused::Unbounded) => Some(("unbounded", None)),
        None => None,
    };
    let exact = MultipartLimits::new()
        .bytes(body.len())
        .parts(2)
        .part_bytes(5);
    assert_eq!(read(exact), None);
    assert_eq!(read(exact.parts(1)), Some(("too_many", Some(1))));
    assert_eq!(read(exact.part_bytes(4)), Some(("part_too_long", Some(1))));
    assert_eq!(read(exact.bytes(body.len() - 1)), Some(("too_long", None)));
}

#[test]
fn each_refusal_of_a_form_in_parts_has_its_status_and_its_sentence() {
    let boundary = Boundary::new("b").unwrap();
    let fault = |body: &str, limits| {
        lunarlight_http::Multipart::read(body.as_bytes(), &boundary, limits).unwrap_err()
    };
    let unopened = fault("nothing", MultipartLimits::new());
    let too_long = fault("nothing", MultipartLimits::new().bytes(1));
    let part_too_long = fault(
        &format!("{}--b--", part("a", "one")),
        MultipartLimits::new().part_bytes(2),
    );
    for (refused, status, sentence) in [
        (
            MultipartRefused::Unbounded,
            400,
            "the request's Content-Type names no one boundary of a form in parts".to_owned(),
        ),
        (
            MultipartRefused::Unread { fault: unopened },
            400,
            format!("the body is not a form in parts the application reads: {unopened}"),
        ),
        (
            MultipartRefused::Unread { fault: too_long },
            413,
            format!("the body is not a form in parts the application reads: {too_long}"),
        ),
        (
            MultipartRefused::Unread {
                fault: part_too_long,
            },
            413,
            format!("the body is not a form in parts the application reads: {part_too_long}"),
        ),
    ] {
        assert_eq!(
            (refused.kind(), refused.status().as_u16()),
            ("multipart", status)
        );
        assert_eq!(refused.to_string(), sentence);
        let refusal = Refusal::from(refused);
        assert_eq!(
            (refusal.kind(), refusal.status().as_u16()),
            ("multipart", status)
        );
        assert_eq!(refusal.to_string(), sentence);
        let Refusal::Feature { refused: feature } = refusal else {
            panic!("a refusal of a form in parts is a feature's");
        };
        assert_eq!(feature.refused::<MultipartRefused>(), Some(&refused));
        assert_eq!(
            feature.explanation(),
            [
                "The request's body is not a form in parts the application reads.",
                UNDONE,
                "Send the body as RFC 7578 writes multipart/form-data, its boundary named once in the Content-Type, within the bounds the detail names.",
            ]
        );
    }
}
