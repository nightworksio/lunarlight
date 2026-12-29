use http::HeaderValue;

use super::*;

#[test]
fn an_answer_is_one_fetch_can_make_with_the_length_a_head_is_told() {
    let mut response = Response::default();
    let length = HeaderValue::from_static("6");
    response.headers_mut().insert("content-length", length);
    let told = fetched(response);
    assert_eq!(told.status, 200);
    assert_eq!(told.fields, [("content-length".to_owned(), b"6".to_vec())]);
    let mut response = Response::new(b"x".to_vec());
    *response.status_mut() = http::StatusCode::PROCESSING;
    let refused = fetched(response);
    assert_eq!((refused.status, refused.body), (500, None));
}

#[test]
fn a_body_its_handler_packed_is_told_from_one_the_runtime_may_pack() {
    let mut response = Response::new(b"packed".to_vec());
    assert!(!is_packed(&fetched(response.clone())));
    let gzip = HeaderValue::from_static("gzip");
    response.headers_mut().insert("content-encoding", gzip);
    assert!(is_packed(&fetched(response)));
}
