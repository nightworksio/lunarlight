use super::*;

/// What `reading` comes to when the host answers each ask from `body`, as
/// much as was asked at most, until the body ends; and how many bytes each
/// ask was for.
fn read(mut reading: Reading, body: &[u8]) -> (Vec<u8>, Vec<u64>) {
    let mut asked = Vec::new();
    let mut rest = body;
    while let Some(wanted) = reading.wanted() {
        asked.push(wanted);
        if rest.is_empty() {
            reading.ended();
            continue;
        }
        let size = usize::try_from(wanted).unwrap().min(rest.len());
        let (part, after) = rest.split_at(size);
        reading.took(part);
        rest = after;
    }
    (reading.into_body(), asked)
}

#[test]
fn a_body_within_the_limit_is_read_whole_and_one_byte_more_is_asked_for() {
    let (body, asked) = read(Reading::new(Some(10), Some(4)), b"ping");
    assert_eq!(body, b"ping");
    assert_eq!(asked, [11, 7]);
    let (body, _) = read(Reading::new(Some(4), None), b"ping");
    assert_eq!(body, b"ping");
}

#[test]
fn a_body_past_the_limit_is_read_one_byte_past_it_and_no_further() {
    let (body, asked) = read(Reading::new(Some(4), None), b"pingpong");
    assert_eq!(body, b"pingp");
    assert_eq!(asked, [5]);
    let mut reading = Reading::new(Some(4), None);
    reading.took(b"pingpong");
    assert_eq!(reading.wanted(), None);
    assert_eq!(reading.into_body(), b"pingp");
}

#[test]
fn a_limit_of_nothing_reads_one_byte_to_tell_an_empty_body_from_another() {
    let (body, asked) = read(Reading::new(Some(0), None), b"");
    assert_eq!((body, asked), (Vec::new(), vec![1]));
    let (body, asked) = read(Reading::new(Some(0), None), b"x");
    assert_eq!((body, asked), (b"x".to_vec(), vec![1]));
}

#[test]
fn a_body_announced_past_the_limit_is_not_read() {
    let reading = Reading::new(Some(4), Some(5));
    assert_eq!(reading.wanted(), None);
    let (body, asked) = read(reading, b"pingp");
    assert_eq!((body, asked), (Vec::new(), Vec::new()));
    let (body, _) = read(Reading::new(Some(4), Some(4)), b"ping");
    assert_eq!(body, b"ping");
}

#[test]
fn without_a_limit_a_body_is_read_whole_a_part_at_a_time() {
    let whole = vec![7_u8; 70_000];
    let (body, asked) = read(Reading::new(None, Some(1)), &whole);
    assert_eq!(body, whole);
    assert_eq!(asked, [PART, PART, PART]);
}

#[test]
fn a_large_limit_asks_a_part_at_a_time() {
    let reading = Reading::new(Some(1 << 20), None);
    assert_eq!(reading.wanted(), Some(PART));
    let mut reading = Reading::new(Some(usize::try_from(PART).unwrap()), None);
    reading.took(&vec![1_u8; 65_535]);
    assert_eq!(reading.wanted(), Some(2));
}

#[test]
fn a_body_the_host_ended_asks_for_nothing_more() {
    let mut reading = Reading::new(None, None);
    reading.took(b"part");
    assert_eq!(reading.wanted(), Some(PART));
    reading.ended();
    assert_eq!(reading.wanted(), None);
    assert_eq!(reading.into_body(), b"part");
}
