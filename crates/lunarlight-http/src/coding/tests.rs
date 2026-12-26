use super::*;

const BOTH: [&str; 2] = [GZIP, IDENTITY];

#[test]
fn a_coding_is_chosen_by_its_weight_and_then_by_the_server() {
    for (field, chosen) in [
        ("gzip", Some(GZIP)),
        ("gzip, deflate, br", Some(GZIP)),
        ("GZip;Q=0.001", Some(GZIP)),
        ("gzip;q=0.5, identity;q=0.4", Some(GZIP)),
        ("gzip;q=0.5, identity;q=0.5", Some(GZIP)),
        ("gzip;q=0.5, identity;q=0.501", Some(IDENTITY)),
        ("gzip;q=0.1, *;q=0.2", Some(IDENTITY)),
        ("*", Some(GZIP)),
        ("*;q=0", None),
        ("*;q=0, gzip", Some(GZIP)),
        ("*;q=0, identity;q=0.1", Some(IDENTITY)),
        ("gzip;q=0", Some(IDENTITY)),
        ("gzip;q=0, *", Some(IDENTITY)),
        ("gzip, gzip;q=0", Some(IDENTITY)),
        ("identity;q=0", None),
        ("identity;q=0, br", None),
        ("br", Some(IDENTITY)),
        ("x-gzip", Some(GZIP)),
        ("", Some(IDENTITY)),
        (" , ,", Some(IDENTITY)),
    ] {
        assert_eq!(choose(Some(field), &BOTH), chosen, "{field}");
    }
    let offered = ["compress", "br", "gzip"];
    assert_eq!(choose(Some("gzip, br"), &offered), Some("br"));
    assert_eq!(choose(Some("x-compress"), &offered), Some("compress"));
    assert_eq!(choose(Some("deflate"), &offered), None);
    assert_eq!(choose(Some("gzip"), &[]), None);
}

#[test]
fn a_request_with_no_field_is_answered_as_it_is_where_that_is_offered() {
    assert_eq!(choose(None, &BOTH), Some(IDENTITY));
    assert_eq!(choose(None, &["br", GZIP]), Some("br"));
    assert_eq!(choose(None, &[]), None);
    // An empty one says that nothing but that is taken.
    assert_eq!(choose(Some(""), &["br", GZIP]), None);
}

#[test]
fn an_entry_that_is_not_written_as_one_is_passed_over() {
    for entry in [
        "gzip;",
        "gzip;q",
        "gzip;x=1",
        "gzip;q=2",
        "gzip;q=1.001",
        "gzip;q=0.0001",
        "gzip;q=0.x",
        "gzip;q=.5",
        "gzip;q=",
        "gzip;q = 1",
        "gzip;q=1 ;a=b",
        "gzip br",
        "\"gzip\"",
    ] {
        assert_eq!(choose(Some(entry), &BOTH), Some(IDENTITY), "{entry}");
        let beside = format!("{entry}, br");
        assert_eq!(choose(Some(&beside), &[GZIP, "br"]), Some("br"), "{entry}");
    }
    let after = |others: usize| format!("{}gzip", "br,".repeat(others));
    assert_eq!(choose(Some(&after(MOST_CODINGS - 1)), &BOTH), Some(GZIP));
    assert_eq!(choose(Some(&after(MOST_CODINGS)), &BOTH), Some(IDENTITY));
}

#[test]
fn a_weight_is_read_in_thousandths() {
    for (text, thousandths) in [
        ("0", Some(0)),
        ("0.", Some(0)),
        ("0.5", Some(500)),
        ("0.05", Some(50)),
        ("0.999", Some(999)),
        ("1", Some(1000)),
        ("1.000", Some(1000)),
        ("1.1", None),
        ("0.1234", None),
        ("00", None),
        ("", None),
        ("0.+1", None),
        ("0,5", None),
    ] {
        assert_eq!(weight(text), thousandths, "{text}");
    }
}

#[test]
fn what_an_answer_varies_by_is_named_once() {
    for (present, written) in [
        (None, "Accept-Encoding"),
        (Some(""), "Accept-Encoding"),
        (Some(" , "), "Accept-Encoding"),
        (Some("Origin"), "Origin, Accept-Encoding"),
        (Some("Origin,Cookie"), "Origin, Cookie, Accept-Encoding"),
        (Some("accept-encoding"), "accept-encoding"),
        (Some("Accept-Encoding, Origin"), "Accept-Encoding, Origin"),
        (Some("Accept"), "Accept, Accept-Encoding"),
        (Some("*"), "*"),
        (Some("Origin, *"), "*"),
    ] {
        assert_eq!(vary(present, ACCEPT_ENCODING), written, "{present:?}");
    }
    assert_eq!(vary(Some("Origin"), "*"), "*");
}

#[test]
fn a_tag_of_other_bytes_is_weak() {
    for (tag, weak) in [
        ("\"v1\"", Some("W/\"v1\"")),
        ("W/\"v1\"", Some("W/\"v1\"")),
        ("\"\"", Some("W/\"\"")),
        ("\"!~\"", Some("W/\"!~\"")),
        ("\"", None),
        ("v1", None),
        ("\"v1", None),
        ("v1\"", None),
        ("w/\"v1\"", None),
        ("W/W/\"v1\"", None),
        ("\"a\"b\"", None),
        ("\"a b\"", None),
        ("\"é\"", None),
        ("\"v1\" ", None),
        ("", None),
    ] {
        assert_eq!(weakened(tag).as_deref(), weak, "{tag}");
    }
}
