use lunarlight_said::Says;

use super::*;
use crate::{Options, parse};

/// The example of RFC 6901, section 5.
const EXAMPLE: &str = r#"{
  "foo": ["bar", "baz"],
  "": 0,
  "a/b": 1,
  "c%d": 2,
  "e^f": 3,
  "g|h": 4,
  "i\\j": 5,
  "k\"l": 6,
  " ": 7,
  "m~n": 8
}"#;

fn pointed(text: &str, pointer: &str) -> Option<String> {
    let document = parse(text, &Options::new()).unwrap();
    let pointer = Pointer::parse(pointer).unwrap();
    document.pointed(&pointer).map(|node| node.raw().to_owned())
}

#[test]
fn every_example_of_rfc_6901_names_what_it_says() {
    for (pointer, raw) in [
        ("", EXAMPLE),
        ("/foo", r#"["bar", "baz"]"#),
        ("/foo/0", r#""bar""#),
        ("/", "0"),
        ("/a~1b", "1"),
        ("/c%d", "2"),
        ("/e^f", "3"),
        ("/g|h", "4"),
        ("/i\\j", "5"),
        ("/k\"l", "6"),
        ("/ ", "7"),
        ("/m~0n", "8"),
    ] {
        assert_eq!(
            pointed(EXAMPLE, pointer).as_deref(),
            Some(raw),
            "{pointer:?}"
        );
    }
}

#[test]
fn a_token_that_names_nothing_names_nothing() {
    for pointer in [
        "/bar",
        "/foo/2",
        "/foo/-",
        "/foo/01",
        "/foo/+1",
        "/foo/1e0",
        "/foo/",
        "/foo/0/x",
        "/a~1b/c",
        "/foo/99999999999999999999999",
    ] {
        assert_eq!(pointed(EXAMPLE, pointer), None, "{pointer:?}");
    }
}

#[test]
fn a_key_written_twice_is_named_by_its_last_member_and_shares_its_pointer() {
    let text = r#"{"a": 1, "a": 2}"#;
    assert_eq!(pointed(text, "/a").as_deref(), Some("2"));
    let document = parse(text, &Options::new()).unwrap();
    let hidden = document.nodes().find(crate::Node::is_shadowed).unwrap();
    assert_eq!(hidden.pointer().to_string(), "/a");
}

#[test]
fn every_value_has_the_pointer_that_names_it() {
    let document = parse(EXAMPLE, &Options::new()).unwrap();
    for node in document.nodes() {
        let pointer = node.pointer();
        assert_eq!(document.pointed(&pointer), Some(node), "{pointer}");
        assert_eq!(Pointer::parse(&pointer.to_string()), Ok(pointer));
    }
    assert!(document.root().pointer().is_root());
}

#[test]
fn a_pointer_is_written_escaped_and_read_back_unescaped_in_order() {
    let pointer = Pointer::root().child("data").child("a/b~c").child("0");
    assert_eq!(pointer.to_string(), "/data/a~1b~0c/0");
    assert_eq!(pointer.tokens().collect::<Vec<_>>(), ["data", "a/b~c", "0"]);
    assert_eq!(
        Pointer::parse("/~01").unwrap().tokens().collect::<Vec<_>>(),
        ["~1"]
    );
    assert_eq!(Pointer::parse("//").unwrap().tokens().count(), 2);
    assert_eq!(Pointer::root().to_string(), "");
    assert!(!Pointer::parse("/").unwrap().is_root());
}

#[test]
fn a_text_that_is_no_pointer_is_refused_where_it_goes_wrong() {
    for (text, kind, at) in [
        ("data", PointerKind::Rooted, 0),
        ("~0", PointerKind::Rooted, 0),
        ("/a~", PointerKind::Escape, 2),
        ("/a~2", PointerKind::Escape, 2),
        ("/é/~x", PointerKind::Escape, 4),
    ] {
        let refused = Pointer::parse(text).unwrap_err();
        assert_eq!((refused.reason(), refused.at()), (kind, at), "{text:?}");
        assert_eq!(refused.kind(), kind.name());
    }
}

#[test]
fn a_pointer_is_held_to_the_limits_of_a_document() {
    let limits = Limits::default().bytes(8).depth(2);
    assert!(Pointer::parse_within("/a/b", &limits).is_ok());
    assert!(Pointer::parse_within("/abcdefg", &limits).is_ok());
    let deep = Pointer::parse_within("/a/b/c", &limits).unwrap_err();
    assert_eq!((deep.kind(), deep.at()), ("too_deep", 4));
    let long = Pointer::parse_within("/abcdefgh", &limits).unwrap_err();
    assert_eq!((long.kind(), long.at()), ("too_long", 8));
}

#[test]
fn an_error_says_where_and_never_what() {
    let refused = Pointer::parse("/token~s3cr3t").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "a `~` in a pointer is written `~0`, and a `/` in a token `~1`, at byte 6"
    );
    assert!(!format!("{refused:?}").contains("s3cr3t"));
    assert_eq!(
        refused.said().json(),
        r#"{"id":"json.placed.pointer","arguments":{"fault":{"id":"json.pointer.escape","arguments":{}},"at":6}}"#
    );
    for (kind, english) in [
        (PointerKind::TooLong, "the pointer is longer than is read"),
        (PointerKind::TooDeep, "the pointer is deeper than is read"),
        (PointerKind::Rooted, "a pointer is empty or starts with `/`"),
        (
            PointerKind::Escape,
            "a `~` in a pointer is written `~0`, and a `/` in a token `~1`",
        ),
    ] {
        assert_eq!(kind.to_string(), english);
        assert_eq!(kind.said().id(), format!("json.pointer.{}", kind.name()));
    }
}
