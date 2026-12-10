use lunarlight_http::Headers;
use lunarlight_http::structured::parse_list;

use super::*;
use crate::message::Request;

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

fn read(written: &str) -> Option<Input> {
    match parse_list(written).unwrap().pop() {
        Some(Member::InnerList(list)) => Input::from_inner_list(list),
        _ => None,
    }
}

#[test]
fn parameters_are_written_in_the_order_they_were_set() {
    let input = Input::new([Component::Method])
        .with_keyid("k")
        .with_created(at(1))
        .with_tag("t")
        .with_alg("ed25519")
        .with_nonce("n")
        .with_expires(at(2))
        .with("x-custom", Bare::Integer(7));
    assert_eq!(
        input.params().as_deref(),
        Ok(
            r#"("@method");keyid="k";created=1;tag="t";alg="ed25519";nonce="n";expires=2;x-custom=7"#
        )
    );
    assert_eq!(input.keyid(), Some("k"));
    assert_eq!(input.created(), Some(at(1)));
    assert_eq!(input.expires(), Some(at(2)));
    assert_eq!(input.nonce(), Some("n"));
    assert_eq!(input.alg(), Some("ed25519"));
    assert_eq!(input.tag(), Some("t"));
    assert_eq!(input.components(), &[Component::Method]);
    assert_eq!(input.parameters().len(), 7);
}

/// A time is written as the whole second it is in, rounded down, so that
/// half a second before 1970 is in the last second before it.
#[test]
fn a_time_is_the_whole_second_it_is_in_before_1970_too() {
    let input = Input::new([Component::Method])
        .with_created(Timestamp::new(0, -500_000_000).unwrap())
        .with_expires(Timestamp::new(-1, -500_000_000).unwrap());
    assert_eq!(
        input.params().as_deref(),
        Ok(r#"("@method");created=-1;expires=-2"#)
    );
    assert_eq!(input.created(), Some(at(-1)));
}

#[test]
fn a_parameter_set_again_keeps_its_place() {
    let input = Input::new([])
        .with_created(at(1))
        .with_keyid("k")
        .with_created(at(5));
    assert_eq!(input.params().as_deref(), Ok(r#"();created=5;keyid="k""#));
}

#[test]
fn a_parameter_of_another_type_reads_as_absent() {
    let input = read(r#"();created="1";expires=?1;nonce=1;alg=a;keyid=:AA==:;tag=2"#).unwrap();
    assert_eq!(input.created(), None);
    assert_eq!(input.expires(), None);
    assert_eq!(input.nonce(), None);
    assert_eq!(input.alg(), None);
    assert_eq!(input.keyid(), None);
    assert_eq!(input.tag(), None);
    assert!(!input.typed());
    let empty = Input::new([]);
    assert_eq!(empty.created(), None);
    assert_eq!(empty.keyid(), None);
    assert!(empty.typed());
}

#[test]
fn only_the_parameters_rfc_9421_defines_are_held_to_a_type() {
    for (written, typed) in [
        (
            r#"();created=1;expires=2;nonce="n";alg="a";keyid="k";tag="t";other=:AA==:"#,
            true,
        ),
        ("();created=1.5", false),
        ("();expires=\"2\"", false),
        ("();created=999999999999999", false),
        ("();nonce=1", false),
        ("();alg=?1", false),
        ("();keyid=k", false),
        ("();tag=1", false),
    ] {
        assert_eq!(
            read(written).map(|input| input.typed()),
            Some(typed),
            "{written}"
        );
    }
}

#[test]
fn an_input_written_as_it_was_read_keeps_its_identifiers_as_they_were_written() {
    let input = read(r#"("d";req;key="k" "@method");b=1;a=2"#).unwrap();
    assert_eq!(
        input.params().as_deref(),
        Ok(r#"("d";req;key="k" "@method");b=1;a=2"#)
    );
    assert_eq!(
        input.components(),
        &[
            Component::Member {
                field: "d".to_owned(),
                key: "k".to_owned()
            }
            .of_request(),
            Component::Method
        ]
    );
    assert_eq!(read(r#"("@method" "@request-target")"#), None);
}

#[test]
fn a_component_covered_twice_makes_no_base() {
    let headers = Headers::received([("X-A", "1")]);
    let message = Message::Request(Request {
        method: "GET",
        target: "https://example.com/",
        headers: &headers,
    });
    let twice = Input::new([
        Component::field("x-a"),
        Component::Method,
        Component::field("x-a"),
    ]);
    assert_eq!(
        twice.base(&message),
        Err(BaseError::Repeated {
            component: "x-a".to_owned()
        })
    );
    let reordered = read(r#"("x";req;bs "x";bs;req)"#).unwrap();
    assert_eq!(
        reordered.base(&message),
        Err(BaseError::Repeated {
            component: "x".to_owned()
        })
    );
    let distinct = Input::new([Component::field("x-a"), Component::Bytes("x-a".to_owned())]);
    assert!(distinct.base(&message).is_ok());
}

#[test]
fn a_parameter_a_field_cannot_hold_makes_no_base_and_no_fields() {
    let headers = Headers::new();
    let message = Message::Request(Request {
        method: "GET",
        target: "https://example.com/",
        headers: &headers,
    });
    let input = Input::new([]).with_nonce("caf\u{e9}");
    assert_eq!(input.params(), Err(BaseError::Unwritable));
    assert_eq!(input.base(&message).map(|_| ()), Err(BaseError::Unwritable));
    assert_eq!(
        input.fields("sig", b"x").map(|_| ()),
        Err(BaseError::Unwritable)
    );
    let bad_name = Input::new([Component::Field("caf\u{e9}".to_owned())]);
    assert_eq!(
        bad_name.base(&message).map(|_| ()),
        Err(BaseError::Unwritable)
    );
    let good = Input::new([]);
    for label in ["Sig", "", "1a", "a b"] {
        assert_eq!(
            good.fields(label, b"x").map(|_| ()),
            Err(BaseError::Unwritable),
            "{label}"
        );
    }
}

#[test]
fn the_fields_are_a_dictionary_of_one_member_each() {
    let input = Input::new([Component::Method, Component::Path.of_request()]).with_created(at(3));
    assert_eq!(
        input.fields("sig1", b"hello"),
        Ok([
            (
                "signature-input",
                r#"sig1=("@method" "@path";req);created=3"#.to_owned()
            ),
            ("signature", "sig1=:aGVsbG8=:".to_owned()),
        ])
    );
}

#[test]
fn the_base_is_shown_by_its_length_only() {
    let headers = Headers::received([("Authorization", "Bearer hunter2")]);
    let message = Message::Request(Request {
        method: "GET",
        target: "https://example.com/",
        headers: &headers,
    });
    let base = Input::new([Component::field("authorization")])
        .base(&message)
        .unwrap();
    assert!(String::from_utf8_lossy(base.expose()).contains("hunter2"));
    assert!(!format!("{base:?}").contains("hunter2"));
}
