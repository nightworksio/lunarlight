use http::Request;

use super::*;
use crate::app::App;
use crate::testing::{answered, kind};

/// A parameter read as a small number.
struct Id;

impl Parameter for Id {
    const NAME: &str = "id";
    type Value = u8;
}

/// What an application of the route `/notes/{name}/{id}` that takes the
/// `id` answers a `GET` of `path`.
fn got(path: &str) -> crate::Response {
    let app = App::new(())
        .get("/notes/{name}/{id}", |Param(id): Param<Id>| async move {
            id.to_string()
        })
        .unwrap();
    answered(&app, Request::get(path).body(Vec::new()).unwrap())
}

#[test]
fn a_parameter_is_the_value_its_name_has_in_the_path_read_as_its_type() {
    assert_eq!(got("/notes/a/7").body(), b"7");
    assert_eq!(got("/notes/a/%37").body(), b"7");
}

#[test]
fn a_value_that_is_no_text_or_not_of_the_type_refuses_the_request() {
    for (path, refused) in [
        ("/notes/a/%FF", "parameter"),
        ("/notes/a/300", "unreadable"),
    ] {
        let response = got(path);
        assert_eq!(response.status(), 400, "{path}");
        assert_eq!(kind(&response), refused, "{path}");
    }
}

#[test]
fn a_parameter_the_route_does_not_name_is_the_application_s_fault() {
    let app = App::new(()).get("/notes", |_: Param<Id>| async {}).unwrap();
    let refused = answered(&app, Request::get("/notes").body(Vec::new()).unwrap());
    assert_eq!(refused.status(), 500);
    assert_eq!(kind(&refused), "unwired");
}

#[test]
fn a_parameter_shows_its_name_and_never_its_value() {
    assert_eq!(format!("{:?}", Param::<Id>(7)), r#"Param("id")"#);
}

#[test]
fn a_value_that_holds_a_control_character_refuses_the_request() {
    for path in [
        "/notes/a/%00",
        "/notes/a/7%0A",
        "/notes/a/%7F",
        "/notes/a/%C2%85",
    ] {
        let response = got(path);
        assert_eq!(response.status(), 400, "{path}");
        assert_eq!(kind(&response), "parameter", "{path}");
    }
}

#[test]
fn a_segment_is_a_value_that_names_one_thing_in_a_place() {
    for good in ["notes.txt", "a b", ".hidden", "caf\u{e9}"] {
        assert_eq!(good.parse::<Segment>().unwrap().as_str(), good);
    }
    for bad in [
        "", ".", "..", "...", "a/b", "a\\b", "a\0b", "a\nb", "a\u{85}b",
    ] {
        assert_eq!(bad.parse::<Segment>(), Err(SegmentError), "{bad:?}");
    }
    let segment: Segment = "token".parse().unwrap();
    assert_eq!(format!("{segment:?}"), "Segment { length: 5, .. }");
    assert_eq!(segment.into_string(), "token");
    let said = SegmentError.to_string();
    assert_eq!(said, "the value cannot be one segment of a path");
    assert_eq!(SegmentError.kind(), "segment");
}

/// A file's name, read as one segment of a path.
struct Name;

impl Parameter for Name {
    const NAME: &str = "name";
    type Value = Segment;
}

#[test]
fn a_parameter_read_as_a_segment_refuses_a_climb_out_of_its_place() {
    let app = App::new(())
        .get("/files/{name}", |Param(name): Param<Name>| async move {
            name.into_string()
        })
        .unwrap();
    let get = |path: &str| answered(&app, Request::get(path).body(Vec::new()).unwrap());
    assert_eq!(get("/files/notes.txt").body(), b"notes.txt");
    for climb in ["/files/..%2F..%2Fetc", "/files/a%5Cb", "/files/...."] {
        let refused = get(climb);
        assert_eq!(refused.status(), 400, "{climb}");
        assert_eq!(kind(&refused), "unreadable", "{climb}");
    }
}
