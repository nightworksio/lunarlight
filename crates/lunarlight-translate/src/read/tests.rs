use lunarlight_http::Headers;
use serde::Deserialize;

use super::*;

#[derive(Debug, Deserialize, PartialEq)]
struct Shape {
    a: u8,
}

fn read(response: &Response, limits: &Limits) -> Result<Shape, Error> {
    answer(response, Service::DeepL, limits)
}

#[test]
fn json_is_read_within_its_limits() {
    let limits = Limits::new();
    assert_eq!(
        json("{\"a\":1}", &limits),
        Ok(serde_json::json!({ "a": 1 }))
    );
    // Seven bytes are read within seven, and not within six.
    assert_eq!(
        json("{\"a\":1}", &limits.answer(7)),
        Ok(serde_json::json!({ "a": 1 }))
    );
    assert_eq!(json("{\"a\":1}", &limits.answer(6)), Err(Kind::TooLong));
    assert_eq!(
        json("[[1]]", &limits.depth(2)),
        Ok(serde_json::json!([[1]]))
    );
    assert_eq!(json("[[1]]", &limits.depth(1)), Err(Kind::TooDeep));
    assert_eq!(json("{\"a\":1,\"a\":2}", &limits), Err(Kind::Malformed));
    assert_eq!(json("{", &limits), Err(Kind::Malformed));
    // What the bounded reader takes and serde does not: a byte order mark,
    // and a number no double holds.
    assert_eq!(json("\u{feff}{}", &limits), Err(Kind::Malformed));
    assert_eq!(json("1e999", &limits), Err(Kind::Malformed));
}

#[test]
fn an_answer_is_read_as_its_shape_or_refused_as_what_it_is() {
    let limits = Limits::new();
    let ok = Response::new(200, Headers::new(), "{\"a\":1}");
    assert_eq!(read(&ok, &limits).unwrap(), Shape { a: 1 });
    let refused = Response::new(403, Headers::new(), "{}");
    assert_eq!(
        read(&refused, &limits).unwrap_err().reason(),
        Kind::Unauthorized
    );
    let cut = Response::new(200, Headers::new(), "{}").within(1);
    let error = read(&cut, &limits).unwrap_err();
    assert_eq!((error.reason(), error.most()), (Kind::TooLong, Some(1)));
    let longer = read(&ok, &limits.answer(3)).unwrap_err();
    assert_eq!((longer.reason(), longer.most()), (Kind::TooLong, Some(3)));
    let bytes = Response::new(200, Headers::new(), vec![0xff_u8]);
    assert_eq!(read(&bytes, &limits).unwrap_err().reason(), Kind::Malformed);
    let deep = Response::new(200, Headers::new(), "{\"a\":[[1]]}");
    assert_eq!(
        read(&deep, &limits.depth(2)).unwrap_err().reason(),
        Kind::TooDeep
    );
    for body in ["[1]", "{\"a\":\"x\"}", "{}"] {
        let other = Response::new(200, Headers::new(), body);
        assert_eq!(
            read(&other, &limits).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
}
