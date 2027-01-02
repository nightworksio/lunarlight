use super::*;

fn fault(raw: &str) -> (TargetKind, usize) {
    let refused = Target::read(raw).unwrap_err();
    (refused.reason(), refused.at())
}

#[test]
fn a_target_splits_at_its_first_question_mark() {
    let target = Target::read("/Videos/a/stream?static=true&x=?").unwrap();
    assert_eq!(target.path(), "/Videos/a/stream");
    assert_eq!(target.query(), Some("static=true&x=?"));
    assert_eq!(target.as_str(), "/Videos/a/stream?static=true&x=?");
    assert_eq!(target.to_string(), target.as_str());
    let root = Target::read("/").unwrap();
    assert_eq!((root.path(), root.query()), ("/", None));
    assert_eq!(root.segments(), [""]);
    assert_eq!(Target::read("/a?").unwrap().query(), Some(""));
}

#[test]
fn a_debug_shows_the_path_and_withholds_the_query() {
    let target = Target::read("/cb?code=X&access_token=tok").unwrap();
    assert_eq!(
        format!("{target:?}"),
        r#"Target { path: "/cb", query: Some("[REDACTED]") }"#
    );
    let bare = Target::read("/cb").unwrap();
    assert_eq!(
        format!("{bare:?}"),
        r#"Target { path: "/cb", query: None }"#
    );
    let keyed = Target::read("/tokens/s3cr3t/scopes").unwrap();
    assert_eq!(
        format!("{keyed:?}"),
        r#"Target { path: "/tokens/[REDACTED]/scopes", query: None }"#
    );
}

#[test]
fn parameters_keep_their_order_and_their_bytes() {
    let target = Target::read("/a?a=1&&b&c=x=y&").unwrap();
    assert_eq!(
        target.pairs(),
        [("a", Some("1")), ("b", None), ("c", Some("x=y"))]
    );
    assert_eq!(Target::read("/a").unwrap().pairs(), []);
}

#[test]
fn a_segment_decodes_once_and_keeps_an_encoded_slash_inside_it() {
    let target = Target::read("/Artists/AC%2FDC/%C3%A9t%C3%A9/a%3Fb").unwrap();
    assert_eq!(target.segments(), ["Artists", "AC/DC", "été", "a?b"]);
}

#[test]
fn a_target_in_the_normal_form_is_taken() {
    for raw in [
        "/",
        "/Videos/0123456789abcdef/stream.mkv?static=true",
        "/Items/a/Images/Primary?tag=x&maxWidth=300",
        "/a/b:c@d!e$f&g'h(i)j*k+l,m=n~o_p-q.r",
        "/Users/x?searchTerm=%41&q=%2F%3F",
        "/dir/",
        "/a?b=c?d/e",
    ] {
        assert!(Target::read(raw).is_ok(), "{raw}");
    }
}

#[test]
fn each_rule_names_its_kind_and_the_byte_it_is_broken_at() {
    for (raw, kind, at) in [
        ("http://a/b", TargetKind::NotOrigin, 0),
        ("*", TargetKind::NotOrigin, 0),
        ("", TargetKind::NotOrigin, 0),
        ("/a?b#c", TargetKind::NotOrigin, 4),
        ("/Videos/../Items", TargetKind::Segment, 8),
        ("/.", TargetKind::Segment, 1),
        ("/Videos//a", TargetKind::Segment, 8),
        ("//Videos", TargetKind::Segment, 1),
        ("/Videos/a;b", TargetKind::Segment, 9),
        ("/Videos/a%5cb", TargetKind::Segment, 9),
        ("/public%2F..%2Fadmin", TargetKind::Segment, 1),
        ("/a/..%2Fadmin", TargetKind::Segment, 3),
        ("/a/.%2Fb", TargetKind::Segment, 3),
        ("/a/b%2F%2Fc", TargetKind::Segment, 3),
        ("/a/%2Fb", TargetKind::Segment, 3),
        ("/a/b%2F", TargetKind::Segment, 3),
        ("/a/..%5Cb", TargetKind::Segment, 3),
        ("/Videos/ö", TargetKind::Character, 8),
        ("/a b", TargetKind::Character, 2),
        ("/a\\b", TargetKind::Character, 2),
        ("/a?b c", TargetKind::Character, 4),
        ("/a?b\"c", TargetKind::Character, 4),
        ("/Videos/a%", TargetKind::Escape, 9),
        ("/a%2g", TargetKind::Escape, 2),
        ("/a?b=%zz", TargetKind::Escape, 5),
        ("/a?b=%", TargetKind::Escape, 5),
        ("/a%00b", TargetKind::Control, 2),
        ("/a%0D%0Ab", TargetKind::Control, 2),
        ("/a%1f", TargetKind::Control, 2),
        ("/a%7F", TargetKind::Control, 2),
        ("/%56ideos", TargetKind::NeedlessEscape, 1),
        ("/Videos/%2e%2e/Items", TargetKind::NeedlessEscape, 8),
        ("/a%252f", TargetKind::NeedlessEscape, 2),
        ("/a%7E", TargetKind::NeedlessEscape, 2),
        ("/a%FF", TargetKind::Text, 2),
        ("/ok/a%C3", TargetKind::Text, 5),
        ("/a.", TargetKind::Trimmed, 1),
        ("/b/a%20", TargetKind::Trimmed, 3),
        ("/b/a.%2Fc", TargetKind::Trimmed, 3),
        ("/b/a%20%2Fc", TargetKind::Trimmed, 3),
        ("/a?api%5Fkey=1", TargetKind::EncodedName, 3),
        ("/a?x=1&api%5Fkey=1", TargetKind::EncodedName, 7),
    ] {
        assert_eq!(fault(raw), (kind, at), "{raw}");
    }
}

/// `raw` read with its query as it was written.
fn as_written(raw: &str) -> Result<Target, TargetError> {
    Target::read_as(raw, MOST_BYTES, QueryReading::AsWritten)
}

#[test]
fn a_query_read_as_written_holds_every_seen_byte_of_ascii_but_a_fragment() {
    for byte in 0..=u8::MAX {
        let raw = format!("/a?b={}", char::from(byte));
        let passes = (0x21..=0x7e).contains(&byte) && byte != b'#';
        match as_written(&raw) {
            Ok(target) => {
                assert!(passes, "{byte:#04x}");
                assert_eq!(target.as_str(), raw);
            }
            Err(refused) => {
                assert!(!passes, "{byte:#04x}");
                let kind = if byte == b'#' {
                    TargetKind::NotOrigin
                } else {
                    TargetKind::Character
                };
                assert_eq!((refused.reason(), refused.at()), (kind, 5), "{byte:#04x}");
            }
        }
    }
    let target = as_written("/a?x=a|b&ids[]=1&p=100%&q=%zz?").unwrap();
    assert_eq!(
        target.pairs(),
        [
            ("x", Some("a|b")),
            ("ids[]", Some("1")),
            ("p", Some("100%")),
            ("q", Some("%zz?")),
        ]
    );
}

#[test]
fn a_query_read_as_written_keeps_its_names_plain_and_its_path_held() {
    for (raw, kind, at) in [
        ("/a?x=1&api%5Fkey=1", TargetKind::EncodedName, 7),
        ("/a?100%", TargetKind::EncodedName, 3),
        ("/a?b=c\r\nHost: x", TargetKind::Character, 6),
        ("/a?b=c HTTP/1.1", TargetKind::Character, 6),
        ("/a|b?c=d", TargetKind::Character, 2),
        ("/a[]?c=d", TargetKind::Character, 2),
        ("/a%?c=d", TargetKind::Escape, 2),
        ("/a/../b?c=|", TargetKind::Segment, 3),
        ("/a%2e?c=|", TargetKind::NeedlessEscape, 2),
    ] {
        let refused = as_written(raw).unwrap_err();
        assert_eq!((refused.reason(), refused.at()), (kind, at), "{raw}");
    }
    assert_eq!(QueryReading::default(), QueryReading::Strict);
    assert_eq!(QueryReading::Strict.name(), "strict");
    assert_eq!(QueryReading::AsWritten.name(), "as_written");
}

#[test]
fn a_target_past_its_bound_is_refused_there() {
    let most = format!("/{}", "a".repeat(MOST_BYTES - 1));
    assert!(Target::read(&most).is_ok());
    assert_eq!(
        fault(&format!("{most}a")),
        (TargetKind::TooLong, MOST_BYTES)
    );
    let refused = Target::read_within("/abc", 3).unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("too_long", 3));
}

#[test]
fn an_error_says_where_and_never_what() {
    let refused = Target::read("/a?token=s3cr3t#x").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "a target is a path from the root, without a fragment, at byte 15"
    );
    assert!(!format!("{refused:?}").contains("s3cr3t"));
    for kind in [
        TargetKind::TooLong,
        TargetKind::Segment,
        TargetKind::Character,
        TargetKind::Escape,
        TargetKind::Control,
        TargetKind::NeedlessEscape,
        TargetKind::Text,
        TargetKind::Trimmed,
        TargetKind::EncodedName,
    ] {
        assert_ne!(kind.to_string(), "");
        assert!(
            kind.name()
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '_')
        );
    }
}
