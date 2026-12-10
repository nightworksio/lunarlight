use super::*;

fn refused(bytes: &[u8], limits: Limits) -> (&'static str, Option<usize>) {
    let error = Document::read(bytes, limits).unwrap_err();
    (error.kind(), error.position())
}

fn read(bytes: &[u8]) -> Result<Document<'_>, Error> {
    Document::read(bytes, Limits::new())
}

#[test]
fn one_item_is_read_whole_with_nothing_after_it() {
    let document = read(&[0x82, 0x01, 0x02]).unwrap();
    assert_eq!(document.length(), 3);
    assert_eq!(document.root().array().unwrap().len(), 2);
    assert_eq!(refused(&[0x01, 0x02], Limits::new()), ("trailing", Some(1)));
}

#[test]
fn a_prefix_is_read_up_to_its_end_and_says_where_that_is() {
    let document = Document::read_prefix(&[0xa1, 0x01, 0x02, 0xff, 0xff], Limits::new()).unwrap();
    assert_eq!(document.length(), 3);
    assert_eq!(document.root().raw(), [0xa1, 0x01, 0x02]);
}

#[test]
fn bytes_past_the_limit_are_refused_before_any_is_read() {
    assert_eq!(
        refused(&[0xff, 0xff], Limits::new().bytes(1)),
        ("too_long", None)
    );
    assert!(Document::read(&[0x01], Limits::new().bytes(1)).is_ok());
    assert!(Document::read_prefix(&[0x01, 0xff], Limits::new().bytes(1)).is_err());
}

#[test]
fn bytes_that_end_inside_an_item_are_truncated_where_the_reader_stopped() {
    assert_eq!(refused(&[], Limits::new()), ("truncated", Some(0)));
    assert_eq!(
        refused(&[0x43, 1, 2], Limits::new()),
        ("truncated", Some(0))
    );
    assert_eq!(
        refused(&[0x81, 0x63, 0x61], Limits::new()),
        ("truncated", Some(1))
    );
    // An array of two with one byte left after it holds too few.
    assert_eq!(
        refused(&[0x82, 0x01, 0x82, 0x01], Limits::new()),
        ("truncated", Some(2))
    );
    // An array of two holding one: the second was to begin at the end.
    assert_eq!(
        refused(&[0x82, 0x81, 0x01], Limits::new()),
        ("truncated", Some(3))
    );
}

#[test]
fn a_count_beyond_the_bytes_left_allocates_nothing_and_is_truncated_at_once() {
    let huge_array = [0x9b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
    assert_eq!(refused(&huge_array, Limits::new()), ("truncated", Some(0)));
    let huge_map = [0xbb, 0x80, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(refused(&huge_map, Limits::new()), ("truncated", Some(0)));
    let huge_bytes = [0x5b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
    assert_eq!(refused(&huge_bytes, Limits::new()), ("truncated", Some(0)));
    // A map of one entry needs two items: one byte left is not enough.
    assert_eq!(
        refused(&[0xa1, 0x01], Limits::new()),
        ("truncated", Some(0))
    );
}

#[test]
fn text_that_is_not_utf8_is_refused_where_its_head_is() {
    assert_eq!(
        refused(&[0x81, 0x62, 0xc3, 0x28], Limits::new()),
        ("utf8", Some(1))
    );
    assert_eq!(read(&[0x62, 0xc3, 0xa9]).unwrap().root().text(), Some("é"));
}

#[test]
fn maps_and_arrays_nest_no_deeper_than_the_limit() {
    let three = [0x81, 0x81, 0x81, 0x01];
    assert!(Document::read(&three, Limits::new().depth(3)).is_ok());
    assert_eq!(refused(&three, Limits::new().depth(2)), ("depth", Some(2)));
    assert_eq!(refused(&[0xa0], Limits::new().depth(0)), ("depth", Some(0)));
    assert!(Document::read(&[0x01], Limits::new().depth(0)).is_ok());
    // Empty arrays a stack could not hold are refused at the limit, unread.
    let deep = vec![0x81; 64 * 1024];
    assert_eq!(refused(&deep, Limits::new()), ("depth", Some(16)));
}

#[test]
fn no_more_items_are_read_than_the_limit() {
    let four = [0x83, 0x01, 0x02, 0x03];
    assert!(Document::read(&four, Limits::new().items(4)).is_ok());
    assert_eq!(refused(&four, Limits::new().items(3)), ("items", Some(3)));
    assert_eq!(refused(&[0x01], Limits::new().items(0)), ("items", Some(0)));
}

#[test]
fn the_keys_of_a_map_follow_one_another_as_their_bytes_do() {
    // {1: 0, -1: 0, "a": 0, "aa": 0}
    let sorted = [
        0xa4, 0x01, 0x00, 0x20, 0x00, 0x61, 0x61, 0x00, 0x62, 0x61, 0x61, 0x00,
    ];
    assert!(read(&sorted).is_ok());
    assert_eq!(
        refused(&[0xa2, 0x20, 0x00, 0x01, 0x00], Limits::new()),
        ("unsorted", Some(3))
    );
    assert_eq!(
        refused(&[0xa2, 0x01, 0x00, 0x01, 0x00], Limits::new()),
        ("duplicate_key", Some(3))
    );
    // A shorter key of the same type comes first: 24 is written in two bytes.
    assert_eq!(
        refused(&[0xa2, 0x18, 0x18, 0x00, 0x17, 0x00], Limits::new()),
        ("unsorted", Some(4))
    );
    // Keys that are maps and arrays are compared by all their bytes.
    let nested = [0xa2, 0x81, 0x01, 0x00, 0x81, 0x02, 0x00];
    assert!(read(&nested).is_ok());
    let twice = [0xa2, 0x81, 0x01, 0x00, 0x81, 0x01, 0x00];
    assert_eq!(refused(&twice, Limits::new()), ("duplicate_key", Some(4)));
}

#[test]
fn the_keys_of_each_map_are_ordered_apart_from_another_maps() {
    // [{2: 0}, {1: 0}] and {1: {2: 0, 3: 0}, 2: {1: 0}}
    assert!(read(&[0x82, 0xa1, 0x02, 0x00, 0xa1, 0x01, 0x00]).is_ok());
    let nested = [
        0xa2, 0x01, 0xa2, 0x02, 0x00, 0x03, 0x00, 0x02, 0xa1, 0x01, 0x00,
    ];
    assert!(read(&nested).is_ok());
    // A value is never taken for a key: {1: 9, 2: 0} has 9 before 2.
    assert!(read(&[0xa2, 0x01, 0x09, 0x02, 0x00]).is_ok());
}

#[test]
fn every_fault_of_a_head_is_refused_inside_a_document_too() {
    assert_eq!(
        refused(&[0x82, 0x01, 0xc0], Limits::new()),
        ("tag", Some(2))
    );
    assert_eq!(
        refused(&[0x82, 0x01, 0xf9, 0, 0], Limits::new()),
        ("float", Some(2))
    );
    // A head is read whole before what it is is asked.
    assert_eq!(
        refused(&[0x82, 0x01, 0xfb], Limits::new()),
        ("truncated", Some(2))
    );
    assert_eq!(
        refused(&[0x9f, 0xff], Limits::new()),
        ("indefinite", Some(0))
    );
    assert_eq!(
        refused(&[0x81, 0xff], Limits::new()),
        ("indefinite", Some(1))
    );
}
