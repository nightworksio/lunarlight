use http::HeaderMap;
use http::header::{CONTENT_LENGTH, HeaderValue};

use super::*;

/// What `taken` comes to when the host answers each ask from `body`, as
/// much as was asked at most, until the body ends; and how many bytes each
/// ask was for.
fn read(mut taken: Taken, body: &[u8]) -> (Vec<u8>, Vec<u64>) {
    let mut asked_for = Vec::new();
    let mut rest = body;
    while let Some(wanted) = asked(&taken) {
        asked_for.push(wanted);
        if rest.is_empty() {
            break;
        }
        let size = usize::try_from(wanted).unwrap().min(rest.len());
        let (part, after) = rest.split_at(size);
        taken.took(part);
        rest = after;
    }
    (taken.into_body(), asked_for)
}

#[test]
fn a_part_of_nothing_is_no_part() {
    assert_eq!(any(Vec::new()), None);
    assert_eq!(any(b"p".to_vec()), Some(b"p".to_vec()));
}

#[test]
fn a_body_that_came_too_late_is_told_from_one_that_broke_off() {
    assert_eq!(went(Unread::Late), "did not arrive in time");
    assert_eq!(went(Unread::Broken), "broke off");
}

/// Nothing taken yet of a body held to `most`, which announces `length`
/// where it is given.
fn taken(most: Option<usize>, length: Option<&str>) -> Taken {
    let mut headers = HeaderMap::new();
    if let Some(length) = length {
        headers.insert(CONTENT_LENGTH, HeaderValue::from_str(length).unwrap());
    }
    Taken::new(most, &headers)
}

#[test]
fn a_body_within_the_limit_is_read_whole_and_one_byte_more_is_asked_for() {
    let (body, asked) = read(taken(Some(10), Some("4")), b"ping");
    assert_eq!(body, b"ping");
    assert_eq!(asked, [11, 7]);
    let (body, _) = read(taken(Some(4), None), b"ping");
    assert_eq!(body, b"ping");
}

#[test]
fn a_body_past_the_limit_is_read_one_byte_past_it_and_no_further() {
    let (body, asked) = read(taken(Some(4), None), b"pingpong");
    assert_eq!(body, b"pingp");
    assert_eq!(asked, [5]);
}

#[test]
fn a_limit_of_nothing_reads_one_byte_to_tell_an_empty_body_from_another() {
    let (body, asked) = read(taken(Some(0), None), b"");
    assert_eq!((body, asked), (Vec::new(), vec![1]));
    let (body, asked) = read(taken(Some(0), None), b"x");
    assert_eq!((body, asked), (b"x".to_vec(), vec![1]));
}

#[test]
fn a_body_announced_past_the_limit_is_not_read() {
    let (body, asked) = read(taken(Some(4), Some("5")), b"pingp");
    assert_eq!((body, asked), (Vec::new(), Vec::new()));
    let (body, _) = read(taken(Some(4), Some("4")), b"ping");
    assert_eq!(body, b"ping");
}

#[test]
fn without_a_limit_a_body_is_read_whole_a_part_at_a_time() {
    let whole = vec![7_u8; 70_000];
    let (body, asked) = read(taken(None, Some("1")), &whole);
    assert_eq!(body, whole);
    assert_eq!(asked, [MOST_PART, MOST_PART, MOST_PART]);
}

#[test]
fn a_large_limit_asks_a_part_at_a_time() {
    assert_eq!(asked(&taken(Some(1 << 20), None)), Some(MOST_PART));
    let mut nearly = taken(Some(usize::try_from(MOST_PART).unwrap()), None);
    nearly.took(&vec![1_u8; 65_535]);
    assert_eq!(asked(&nearly), Some(2));
}
