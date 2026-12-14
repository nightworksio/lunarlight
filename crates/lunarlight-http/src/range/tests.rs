use super::*;

/// What `field` is refused as, read as a `Range`.
fn refused(field: &str) -> (&'static str, usize) {
    let fault = ByteRanges::read(field).unwrap_err();
    (fault.kind(), fault.at())
}

/// What `field` is refused as, read as a `Content-Range`.
fn content_refused(field: &str) -> (&'static str, usize) {
    let fault = ContentRange::read(field).unwrap_err();
    (fault.kind(), fault.at())
}

/// A response of `status` with `headers`.
fn answered(status: u16, headers: &[(&str, &str)]) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), "")
}

/// What came back for `asked`, answered `status` with `content_range`.
fn kind_received(asked: Option<ByteRange>, status: u16, content_range: &str) -> &'static str {
    received(
        asked,
        &answered(status, &[("Content-Range", content_range)]),
    )
    .unwrap_err()
    .kind()
}

#[test]
fn a_range_is_made_as_a_reader_asks_for_one() {
    assert_eq!(ByteRange::starting_at(1024).to_string(), "1024-");
    assert_eq!(ByteRange::span(100, 149).unwrap().to_string(), "100-149");
    assert_eq!(ByteRange::span(5, 5).unwrap().to_string(), "5-5");
    assert_eq!(ByteRange::span(5, 4), None);
    assert_eq!(ByteRange::reading(0, 2).unwrap().to_string(), "0-1");
    assert_eq!(ByteRange::reading(100, 50).unwrap().to_string(), "100-149");
    assert_eq!(ByteRange::reading(7, 1).unwrap().to_string(), "7-7");
    assert_eq!(ByteRange::reading(7, 0), None);
    assert_eq!(ByteRange::reading(u64::MAX, 2), None);
    assert_eq!(
        ByteRange::reading(u64::MAX, 1).unwrap().last(),
        Some(u64::MAX)
    );
    assert_eq!(ByteRange::suffix(500).unwrap().to_string(), "-500");
    assert_eq!(ByteRange::suffix(0), None);
}

#[test]
fn a_range_says_what_it_names() {
    let from = ByteRange::starting_at(3);
    assert_eq!(
        (from.first(), from.last(), from.suffix_length()),
        (Some(3), None, None)
    );
    let span = ByteRange::span(3, 9).unwrap();
    assert_eq!(
        (span.first(), span.last(), span.suffix_length()),
        (Some(3), Some(9), None)
    );
    let suffix = ByteRange::suffix(4).unwrap();
    assert_eq!(
        (suffix.first(), suffix.last(), suffix.suffix_length()),
        (None, None, Some(4))
    );
}

#[test]
fn a_range_reads_the_part_of_a_whole_that_is_there() {
    let part =
        |range: ByteRange, length| range.within(length).map(|part| (part.first(), part.last()));
    assert_eq!(part(ByteRange::starting_at(10), 100), Some((10, 99)));
    assert_eq!(part(ByteRange::starting_at(99), 100), Some((99, 99)));
    assert_eq!(part(ByteRange::starting_at(100), 100), None);
    assert_eq!(part(ByteRange::span(10, 19).unwrap(), 100), Some((10, 19)));
    assert_eq!(part(ByteRange::span(90, 199).unwrap(), 100), Some((90, 99)));
    assert_eq!(part(ByteRange::span(100, 199).unwrap(), 100), None);
    assert_eq!(part(ByteRange::suffix(10).unwrap(), 100), Some((90, 99)));
    assert_eq!(part(ByteRange::suffix(500).unwrap(), 100), Some((0, 99)));
    assert_eq!(part(ByteRange::suffix(100).unwrap(), 100), Some((0, 99)));
    assert_eq!(part(ByteRange::suffix(1).unwrap(), 0), None);
    assert_eq!(part(ByteRange::starting_at(0), 0), None);
}

#[test]
fn a_part_counts_its_bytes() {
    assert_eq!(Part::new(10, 19).unwrap().length(), 10);
    assert_eq!(Part::new(5, 5).unwrap().length(), 1);
    assert_eq!(Part::new(0, u64::MAX).unwrap().length(), u64::MAX);
    assert_eq!(Part::new(6, 5), None);
}

#[test]
fn a_range_field_is_read_and_written_back_in_one_form() {
    let read = |field: &str| ByteRanges::read(field).unwrap().to_string();
    assert_eq!(read("bytes=0-499"), "bytes=0-499");
    assert_eq!(read("Bytes=0-0,-1"), "bytes=0-0, -1");
    assert_eq!(read(" bytes=500-600 , 601-999\t"), "bytes=500-600, 601-999");
    assert_eq!(read("bytes=,9500-, ,"), "bytes=9500-");
    assert_eq!(read("bytes=007-08"), "bytes=7-8");
    assert_eq!(read("bytes=-0"), "bytes=-0");
    assert_eq!(
        read("bytes=0-18446744073709551615"),
        "bytes=0-18446744073709551615"
    );
    let ranges = ByteRanges::read("bytes=1-2,5-").unwrap();
    assert_eq!(
        ranges.ranges(),
        [ByteRange::span(1, 2).unwrap(), ByteRange::starting_at(5)]
    );
}

#[test]
fn a_range_field_that_is_not_read_names_its_fault_and_where() {
    assert_eq!(refused("items=0-1"), ("unit", 0));
    assert_eq!(refused("  items=0-1"), ("unit", 2));
    assert_eq!(refused("=0-1"), ("malformed", 0));
    assert_eq!(refused(""), ("malformed", 0));
    assert_eq!(refused("bytes"), ("malformed", 5));
    assert_eq!(refused("bytes 0-1"), ("malformed", 5));
    assert_eq!(refused("bytes="), ("malformed", 6));
    assert_eq!(refused("bytes=, ,"), ("malformed", 9));
    assert_eq!(refused("bytes=a-1"), ("malformed", 6));
    assert_eq!(refused("bytes=1"), ("malformed", 7));
    assert_eq!(refused("bytes=1-2 3-4"), ("malformed", 10));
    assert_eq!(refused("bytes=1-2;3-4"), ("malformed", 9));
    assert_eq!(refused("bytes=-"), ("malformed", 7));
    assert_eq!(refused("bytes= 0 -1"), ("malformed", 8));
    assert_eq!(refused("bytes=5-4"), ("backwards", 6));
    assert_eq!(refused("bytes=0-1,9-3"), ("backwards", 10));
    assert_eq!(refused("bytes=18446744073709551616-"), ("number", 6));
    assert_eq!(refused("bytes=0-18446744073709551616"), ("number", 8));
    assert_eq!(refused("bytes=-18446744073709551616"), ("number", 7));
}

#[test]
fn a_range_field_names_no_more_ranges_than_are_read() {
    let most = vec!["0-0"; MOST_RANGES].join(",");
    assert_eq!(
        ByteRanges::read(&format!("bytes={most}"))
            .unwrap()
            .ranges()
            .len(),
        MOST_RANGES
    );
    let field = format!("bytes={most},1-1");
    assert_eq!(refused(&field), ("too_many", field.len() - 3));
    let many = std::iter::repeat_n(ByteRange::starting_at(0), MOST_RANGES);
    assert_eq!(ByteRanges::new(many).unwrap().ranges().len(), MOST_RANGES);
    let more = std::iter::repeat_n(ByteRange::starting_at(0), MOST_RANGES + 1);
    assert_eq!(ByteRanges::new(more), None);
    assert_eq!(ByteRanges::new([]), None);
    assert_eq!(
        ByteRanges::one(ByteRange::suffix(3).unwrap()).to_string(),
        "bytes=-3"
    );
}

#[test]
fn a_content_range_is_read_and_written_back_in_one_form() {
    let read = |field: &str| ContentRange::read(field).unwrap();
    let part = read("bytes 0-99/1000");
    assert_eq!(part.part(), Part::new(0, 99));
    assert_eq!(part.complete(), Some(1000));
    assert_eq!(part.to_string(), "bytes 0-99/1000");
    let unknown = read("BYTES 0-99/*");
    assert_eq!(
        (unknown.part(), unknown.complete()),
        (Part::new(0, 99), None)
    );
    assert_eq!(unknown.to_string(), "bytes 0-99/*");
    let unsatisfied = read(" bytes */1000 ");
    assert_eq!(
        (unsatisfied.part(), unsatisfied.complete()),
        (None, Some(1000))
    );
    assert_eq!(unsatisfied.to_string(), "bytes */1000");
    assert_eq!(read("bytes 99-99/100").to_string(), "bytes 99-99/100");
    assert_eq!(read("bytes */0").complete(), Some(0));
}

#[test]
fn a_content_range_that_is_not_read_names_its_fault_and_where() {
    assert_eq!(content_refused("items 0-1/2"), ("unit", 0));
    assert_eq!(content_refused("/2"), ("malformed", 0));
    assert_eq!(content_refused("bytes=0-1/2"), ("malformed", 5));
    assert_eq!(content_refused("bytes  0-1/2"), ("malformed", 6));
    assert_eq!(content_refused("bytes 0-99"), ("malformed", 10));
    assert_eq!(content_refused("bytes 0-/100"), ("malformed", 8));
    assert_eq!(content_refused("bytes -1/100"), ("malformed", 6));
    assert_eq!(content_refused("bytes */*"), ("malformed", 8));
    assert_eq!(content_refused("bytes *"), ("malformed", 7));
    assert_eq!(content_refused("bytes 0-1/2x"), ("malformed", 11));
    assert_eq!(content_refused("bytes 5-4/10"), ("backwards", 6));
    assert_eq!(content_refused("bytes 0-99/99"), ("beyond", 11));
    assert_eq!(content_refused("bytes 0-99/50"), ("beyond", 11));
    assert_eq!(
        content_refused("bytes 0-1/18446744073709551616"),
        ("number", 10)
    );
}

#[test]
fn a_content_range_is_made_only_where_its_whole_holds_its_part() {
    let part = Part::new(0, 99).unwrap();
    assert_eq!(
        ContentRange::of(part, Some(100)).unwrap().to_string(),
        "bytes 0-99/100"
    );
    assert_eq!(
        ContentRange::of(part, None).unwrap().to_string(),
        "bytes 0-99/*"
    );
    assert_eq!(ContentRange::of(part, Some(99)), None);
    assert_eq!(ContentRange::unsatisfied(7).to_string(), "bytes */7");
}

#[test]
fn a_server_answers_one_part_the_whole_or_none() {
    let answer = |field: &str, length| {
        let answer = ByteRanges::read(field).unwrap().answer(length);
        (
            answer.status(),
            answer.content_range().map(|range| range.to_string()),
        )
    };
    assert_eq!(
        answer("bytes=0-99", 1000),
        (206, Some("bytes 0-99/1000".to_owned()))
    );
    assert_eq!(
        answer("bytes=900-", 1000),
        (206, Some("bytes 900-999/1000".to_owned()))
    );
    assert_eq!(
        answer("bytes=-1", 1000),
        (206, Some("bytes 999-999/1000".to_owned()))
    );
    assert_eq!(
        answer("bytes=0-", 1000),
        (206, Some("bytes 0-999/1000".to_owned()))
    );
    assert_eq!(
        answer("bytes=2000-,0-9", 1000),
        (206, Some("bytes 0-9/1000".to_owned()))
    );
    assert_eq!(answer("bytes=0-9,20-29", 1000), (200, None));
    assert_eq!(answer("bytes=0-9,0-9", 1000), (200, None));
    assert_eq!(
        answer("bytes=1000-", 1000),
        (416, Some("bytes */1000".to_owned()))
    );
    assert_eq!(
        answer("bytes=-0", 1000),
        (416, Some("bytes */1000".to_owned()))
    );
    assert_eq!(answer("bytes=0-", 0), (416, Some("bytes */0".to_owned())));
    assert_eq!(answer("bytes=-5", 0), (200, None));
    assert_eq!(answer("bytes=-0", 0), (416, Some("bytes */0".to_owned())));
}

#[test]
fn a_server_answers_a_range_only_to_one_get_whose_range_reads() {
    let headers = |fields: &[(&str, &str)]| Headers::received(fields.iter().copied());
    let one = headers(&[("Range", "bytes=0-9")]);
    let part = answer(Method::Get, &one, 100);
    assert_eq!(part.status(), 206);
    for method in [
        Method::Head,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
    ] {
        assert_eq!(answer(method, &one, 100), Answer::Whole, "{method}");
    }
    assert_eq!(answer(Method::Get, &headers(&[]), 100), Answer::Whole);
    let two = headers(&[("Range", "bytes=0-9"), ("range", "bytes=0-9")]);
    assert_eq!(answer(Method::Get, &two, 100), Answer::Whole);
    let unread = headers(&[("Range", "items=0-9")]);
    assert_eq!(answer(Method::Get, &unread, 100), Answer::Whole);
    let none = headers(&[("Range", "bytes=200-")]);
    assert_eq!(answer(Method::Get, &none, 100).status(), 416);
}

#[test]
fn the_whole_is_what_came_back_where_nothing_was_asked() {
    assert_eq!(received(None, &answered(200, &[])), Ok(Received::Whole));
    assert_eq!(kind_received(None, 206, "bytes 0-1/2"), "partial");
    assert_eq!(kind_received(None, 404, "bytes 0-1/2"), "status");
}

#[test]
fn a_part_asked_for_is_held_to_what_was_asked() {
    let part = |asked: ByteRange, field: &str| {
        let response = answered(206, &[("Content-Range", field)]);
        received(Some(asked), &response).map(|received| match received {
            Received::Part(range) => range.to_string(),
            Received::Whole => "whole".to_owned(),
        })
    };
    let ok = |field: &str| Ok(field.to_owned());
    let span = ByteRange::span(100, 149).unwrap();
    assert_eq!(part(span, "bytes 100-149/1000"), ok("bytes 100-149/1000"));
    assert_eq!(part(span, "bytes 100-149/*"), ok("bytes 100-149/*"));
    assert_eq!(part(span, "bytes 100-119/120"), ok("bytes 100-119/120"));
    assert_eq!(part(span, "bytes 100-119/*"), ok("bytes 100-119/*"));
    assert_eq!(
        part(span, "bytes 100-119/121").unwrap_err().kind(),
        "other_part"
    );
    assert_eq!(
        part(span, "bytes 101-149/1000").unwrap_err().kind(),
        "other_part"
    );
    assert_eq!(
        part(span, "bytes 100-150/1000").unwrap_err().kind(),
        "other_part"
    );
    let from = ByteRange::starting_at(1024);
    assert_eq!(
        part(from, "bytes 1024-2047/2048"),
        ok("bytes 1024-2047/2048")
    );
    assert_eq!(part(from, "bytes 1024-2000/*"), ok("bytes 1024-2000/*"));
    assert_eq!(
        part(from, "bytes 1024-2000/2048").unwrap_err().kind(),
        "other_part"
    );
    assert_eq!(
        part(from, "bytes 0-2047/2048").unwrap_err().kind(),
        "other_part"
    );
    let suffix = ByteRange::suffix(100).unwrap();
    assert_eq!(part(suffix, "bytes 900-999/1000"), ok("bytes 900-999/1000"));
    assert_eq!(part(suffix, "bytes 0-49/50"), ok("bytes 0-49/50"));
    assert_eq!(
        part(suffix, "bytes 900-999/*").unwrap_err().kind(),
        "other_part"
    );
    assert_eq!(
        part(suffix, "bytes 901-999/1000").unwrap_err().kind(),
        "other_part"
    );
    assert_eq!(
        part(suffix, "bytes 900-998/1000").unwrap_err().kind(),
        "other_part"
    );
    let zero = ByteRanges::read("bytes=-0").unwrap().ranges()[0];
    assert_eq!(part(zero, "bytes 0-0/1").unwrap_err().kind(), "other_part");
}

#[test]
fn a_part_asked_for_that_came_back_otherwise_says_how() {
    let asked = Some(ByteRange::starting_at(0));
    assert_eq!(kind_received(asked, 200, "bytes 0-1/2"), "whole");
    assert_eq!(kind_received(asked, 416, "bytes */2"), "unsatisfiable");
    assert_eq!(kind_received(asked, 500, "bytes 0-1/2"), "status");
    assert_eq!(kind_received(asked, 206, "bytes */2"), "content_range");
    assert_eq!(kind_received(asked, 206, "bytes 0-1"), "content_range");
    let none = received(asked, &answered(206, &[])).unwrap_err();
    assert_eq!(none.kind(), "content_range");
    let two = answered(
        206,
        &[
            ("Content-Range", "bytes 0-1/2"),
            ("Content-Range", "bytes 0-1/2"),
        ],
    );
    assert_eq!(
        received(asked, &two).unwrap_err().reason(),
        PartKind::ContentRange
    );
}

#[test]
fn each_refusal_is_named_and_says_its_rule() {
    for (kind, name, said) in [
        (ByteRangeKind::Unit, "unit", "in bytes"),
        (ByteRangeKind::Malformed, "malformed", "RFC 9110"),
        (ByteRangeKind::Number, "number", "64 bits"),
        (ByteRangeKind::Backwards, "backwards", "before its first"),
        (ByteRangeKind::Beyond, "beyond", "the whole ends"),
        (ByteRangeKind::TooMany, "too_many", "more ranges"),
    ] {
        let error = ByteRangeError { kind, at: 4 };
        assert_eq!((error.reason(), error.kind(), error.at()), (kind, name, 4));
        assert_eq!(error.to_string(), format!("{kind}, at byte 4"));
        assert!(kind.to_string().contains(said), "{kind}");
    }
    for (kind, name, said) in [
        (PartKind::Partial, "partial", "a part came back"),
        (PartKind::Whole, "whole", "the whole came back"),
        (PartKind::Unsatisfiable, "unsatisfiable", "no part"),
        (PartKind::Status, "status", "the status"),
        (PartKind::ContentRange, "content_range", "Content-Range"),
        (PartKind::OtherPart, "other_part", "not the part"),
    ] {
        let error = PartError(kind);
        assert_eq!((error.reason(), error.kind()), (kind, name));
        assert_eq!(error.to_string(), kind.to_string());
        assert!(kind.to_string().contains(said), "{kind}");
    }
}
