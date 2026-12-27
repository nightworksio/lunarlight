use std::error::Error as _;

use lunarlight_secret::Secret;

use super::*;

fn key(byte: u8) -> SharedKey {
    SharedKey::new(Secret::named("CURSOR_KEY", vec![byte; 32])).unwrap()
}

fn notes() -> Keyset {
    Keyset::new(key(7), "notes by id", 2, 100)
}

#[test]
fn a_page_holds_at_least_a_row_and_at_most_what_is_allowed() {
    for (asked, most, held) in [
        (0, 10, 1),
        (1, 10, 1),
        (9, 10, 9),
        (10, 10, 10),
        (11, 10, 10),
        (u32::MAX, 10, 10),
        (5, 0, 1),
        (0, 0, 1),
    ] {
        assert_eq!(bounded(asked, most), held, "{asked} of {most}");
        assert_eq!(Offset::new(1, asked, most).per_page(), held);
        assert_eq!(Keyset::new(key(7), "q", asked, most).per_page(), held);
    }
}

#[test]
fn a_page_is_asked_for_with_one_row_more_and_cut_to_its_size() {
    assert_eq!(peeked(20), 21);
    assert_eq!(peeked(u32::MAX), 4_294_967_296);
    for (read, more) in [(0, false), (1, false), (2, false), (3, true), (4, true)] {
        let mut rows: Vec<usize> = (0..read).collect();
        assert_eq!(kept(&mut rows, 2), more, "{read}");
        assert_eq!(rows.len(), read.min(2));
        assert_eq!(rows, (0..read.min(2)).collect::<Vec<_>>());
    }
}

#[test]
fn a_page_by_its_number_binds_a_limit_and_an_offset() {
    let third = Offset::new(3, 20, 100);
    assert_eq!((third.number(), third.per_page()), (3, 20));
    assert_eq!((third.limit(), third.offset()), (21, 40));
    let first = Offset::new(1, 20, 100);
    assert_eq!((first.limit(), first.offset()), (21, 0));
    // A page below the first is the first.
    assert_eq!(Offset::new(0, 20, 100), first);
    let second = Offset::new(2, 7, 100);
    assert_eq!((second.number(), second.offset()), (2, 7));
    // A page past what a database counts asks for its last row.
    let last = Offset::new(u32::MAX, u32::MAX, u32::MAX);
    assert_eq!((last.limit(), last.offset()), (4_294_967_296, i64::MAX));
}

#[test]
fn a_page_by_its_number_says_whether_more_follow() {
    let second = Offset::new(2, 2, 100);
    assert_eq!(
        second.page(vec!["c", "d", "e"], Some(5)),
        Page {
            items: vec!["c", "d"],
            page: 2,
            per_page: 2,
            total: Some(5),
            more: true
        }
    );
    assert_eq!(
        second.page(vec!["c", "d"], None),
        Page {
            items: vec!["c", "d"],
            page: 2,
            per_page: 2,
            total: None,
            more: false
        }
    );
    let empty = second.page(Vec::<i64>::new(), Some(0));
    assert_eq!(empty.items, Vec::<i64>::new());
    assert!(!empty.more);
}

#[test]
fn a_page_is_written_as_json_its_schema_describes() {
    let page = Offset::new(2, 2, 100).page(vec!["c", "d", "e"], Some(5));
    assert_eq!(
        serde_json::to_string(&page).unwrap(),
        r#"{"items":["c","d"],"page":2,"per_page":2,"total":5,"more":true}"#
    );
    let uncounted = Offset::new(1, 2, 100).page(vec![7], None);
    assert_eq!(
        serde_json::to_string(&uncounted).unwrap(),
        r#"{"items":[7],"page":1,"per_page":2,"more":false}"#
    );
    assert_eq!(
        crate::page_schema!("Note"),
        concat!(
            r##"{"type": "object", "properties": {"items": {"type": "array", "items": "##,
            r##"{"$ref": "#/$defs/Note"}}, "page": {"type": "integer"}, "##,
            r##""per_page": {"type": "integer"}, "total": {"type": "integer"}, "##,
            r##""more": {"type": "boolean"}}, "required": ["items", "page", "per_page", "more"]}"##
        )
    );
    described(crate::page_schema!("Note"), &page, &uncounted);
}

/// Holds the answers `full` and `least` to `schema`: each member either
/// writes is a property of it, and `least` writes those it requires and
/// no other.
fn described(schema: &str, full: &impl Serialize, least: &impl Serialize) {
    let schema: serde_json::Value = serde_json::from_str(schema).unwrap();
    let properties: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
    let required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    let members = |answer: serde_json::Value| -> Vec<String> {
        answer.as_object().unwrap().keys().cloned().collect()
    };
    let full = members(serde_json::to_value(full).unwrap());
    assert_eq!(full.len(), properties.len());
    assert!(full.iter().all(|member| properties.contains(&member)));
    let mut least = members(serde_json::to_value(least).unwrap());
    let mut required: Vec<String> = required.into_iter().map(str::to_owned).collect();
    least.sort();
    required.sort();
    assert_eq!(least, required);
}

#[test]
fn a_slice_is_written_as_json_its_schema_describes() {
    let slice = notes().slice(vec![10_i64, 11, 12], |id| (*id,)).unwrap();
    let next = notes().cursor((11_i64,)).unwrap();
    assert_eq!(
        serde_json::to_string(&slice).unwrap(),
        format!(r#"{{"items":[10,11],"next":"{next}"}}"#)
    );
    let last = notes().slice(vec![12_i64], |id| (*id,)).unwrap();
    assert_eq!(serde_json::to_string(&last).unwrap(), r#"{"items":[12]}"#);
    assert_eq!(
        crate::slice_schema!("Note"),
        concat!(
            r##"{"type": "object", "properties": {"items": {"type": "array", "items": "##,
            r##"{"$ref": "#/$defs/Note"}}, "next": {"type": "string"}}, "required": ["items"]}"##
        )
    );
    described(crate::slice_schema!("Note"), &slice, &last);
}

#[test]
fn a_cursor_is_its_values_and_a_tag_in_the_one_spelling() {
    // The bytes are fixed: a cursor a client holds is read by the next
    // build of the application.
    assert_eq!(
        notes().cursor((11_i64,)),
        Ok("AQAAAAAAAAALyXJlp7qV-jI-RQj8jzZlozK3R5ROMAHwa4-IrcFWTTo".to_owned())
    );
    let every = (None::<i64>, -2_i64, "ada", vec![0_u8, 0xff]);
    assert_eq!(
        notes().cursor(every),
        Ok(
            "AAH__________gIAAAADYWRhAwAAAAIA_we-MzPPZEuFdprkh4tf4t8PxiWa8qQWzgzANQnujUdH"
                .to_owned()
        )
    );
}

#[test]
fn a_cursor_is_read_back_as_the_values_it_was_made_of() {
    type Every = (Option<i64>, i64, String, Vec<u8>, i64, String);
    let keyset = notes();
    let every: Every = (
        None,
        i64::MIN,
        "ada \u{1f319}".to_owned(),
        vec![0, 0xff],
        i64::MAX,
        String::new(),
    );
    let cursor = keyset.cursor(every.clone()).unwrap();
    assert_eq!(keyset.read::<Every>(&cursor), Ok(every.clone()));
    assert_eq!(keyset.after::<Every>(Some(&cursor)), Ok(Some(every)));
    assert_eq!(keyset.after::<Every>(None), Ok(None));
    let none = keyset.cursor(()).unwrap();
    assert_eq!(keyset.read::<Vec<Value>>(&none), Ok(vec![]));
}

#[test]
fn a_cursor_of_another_query_or_key_or_changed_since_is_forged() {
    let keyset = notes();
    let cursor = keyset.cursor((11_i64,)).unwrap();
    assert_eq!(keyset.read::<(i64,)>(&cursor), Ok((11,)));
    let other_query = Keyset::new(key(7), "tags by id", 2, 100);
    assert_eq!(
        other_query.read::<(i64,)>(&cursor),
        Err(CursorError::Forged)
    );
    let other_key = Keyset::new(key(8), "notes by id", 2, 100);
    assert_eq!(other_key.read::<(i64,)>(&cursor), Err(CursorError::Forged));
    // Every byte is under the tag, and the tag is whole.
    let bytes = decode_base64url(&cursor).unwrap();
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        let changed = encode_base64url(&changed);
        assert_eq!(
            keyset.read::<(i64,)>(&changed),
            Err(CursorError::Forged),
            "{at}"
        );
    }
    let empty = encode_base64url(&[0; TAG]);
    assert_eq!(keyset.read::<Vec<Value>>(&empty), Err(CursorError::Forged));
}

#[test]
fn a_query_whose_name_ends_as_another_cursor_begins_reads_none_of_it() {
    // `notes` with a NULL and an integer, and `notes` and a zero byte with
    // the integer alone, are the same bytes one after the other: the
    // name's length is under the tag, so they are not one cursor.
    let wide = Keyset::new(key(7), "notes", 2, 100);
    let cursor = wide.cursor((None::<i64>, 7_i64)).unwrap();
    let bytes = decode_base64url(&cursor).unwrap();
    let cut = encode_base64url(&bytes[1..]);
    let narrow = Keyset::new(key(7), "notes\0", 2, 100);
    assert_eq!(narrow.read::<(i64,)>(&cut), Err(CursorError::Forged));
    assert_eq!(
        narrow.read::<(i64,)>(&narrow.cursor((7_i64,)).unwrap()),
        Ok((7,))
    );
}

#[test]
fn a_cursor_that_is_not_one_is_unreadable() {
    let keyset = notes();
    for cursor in ["", "***", "AQAAAAAAAAAL=", "a b", "A"] {
        assert_eq!(
            keyset.read::<(i64,)>(cursor),
            Err(CursorError::Unreadable),
            "{cursor}"
        );
    }
    // One byte short of a tag is none, and a tag alone is a cursor of no
    // values, which holds or does not.
    let short = encode_base64url(&[0; 31]);
    assert_eq!(keyset.read::<(i64,)>(&short), Err(CursorError::Unreadable));
    assert_eq!(
        keyset.after::<(i64,)>(Some("***")),
        Err(CursorError::Unreadable)
    );
}

#[test]
fn a_cursor_is_as_long_as_the_bound_and_no_longer() {
    let keyset = notes();
    // 731 bytes of text make a cursor of 768 bytes, 1024 characters.
    let longest = keyset.cursor(("a".repeat(731),)).unwrap();
    assert_eq!(longest.len(), MOST_CURSOR);
    assert_eq!(keyset.read::<(String,)>(&longest), Ok(("a".repeat(731),)));
    assert_eq!(keyset.cursor(("a".repeat(732),)), Err(CursorError::Long));
    // One that holds under the key is not read past the bound either.
    let longer = keyset.sealed(&written(&["a".repeat(732).into()]));
    assert_eq!(longer.len(), 1026);
    assert_eq!(keyset.read::<(String,)>(&longer), Err(CursorError::Long));
    assert_eq!(
        keyset.read::<(String,)>(&"A".repeat(1025)),
        Err(CursorError::Long)
    );
}

#[test]
fn a_cursor_that_holds_and_is_not_the_query_s_values_is_unfit() {
    let keyset = notes();
    for body in [
        // A kind that is none.
        &[4][..],
        // An integer cut short.
        &[INTEGER, 0, 0, 0, 0, 0, 0, 0],
        // A length cut short, a text shorter than its length, and one
        // that is no UTF-8.
        &[TEXT, 0, 0, 0],
        &[TEXT, 0, 0, 0, 2, b'a'],
        &[TEXT, 0, 0, 0, 1, 0xff],
        // Bytes shorter than their length.
        &[BYTES, 0, 0, 0, 2, 1],
        &[BYTES, 0xff, 0xff, 0xff, 0xff, 1],
    ] {
        let cursor = keyset.sealed(body);
        assert_eq!(
            keyset.read::<Vec<Value>>(&cursor),
            Err(CursorError::Unfit),
            "{body:?}"
        );
    }
    // Values of another shape than the query is ordered by.
    let text = keyset.cursor(("ada",)).unwrap();
    assert_eq!(keyset.read::<(i64,)>(&text), Err(CursorError::Unfit));
    let two = keyset.cursor((1_i64, 2_i64)).unwrap();
    assert_eq!(keyset.read::<(i64,)>(&two), Err(CursorError::Unfit));
    assert_eq!(
        keyset.read::<Vec<Value>>(&keyset.sealed(&[BYTES, 0, 0, 0, 1, 0xff])),
        Ok(vec![Value::Bytes(vec![0xff])])
    );
}

#[test]
fn a_slice_carries_the_cursor_of_its_last_row_where_more_follow() {
    let keyset = notes();
    assert_eq!(keyset.limit(), 3);
    let first = keyset
        .slice(vec![(10_i64, "a"), (11, "b"), (12, "c")], |row| (row.0,))
        .unwrap();
    assert_eq!(first.items, [(10, "a"), (11, "b")]);
    assert_eq!(first.next, Some(keyset.cursor((11_i64,)).unwrap()));
    for rows in [vec![], vec![(12_i64, "c")], vec![(12, "c"), (13, "d")]] {
        let last = keyset.slice(rows.clone(), |row| (row.0,)).unwrap();
        assert_eq!(
            last,
            Slice {
                items: rows,
                next: None
            }
        );
    }
    assert_eq!(Keyset::new(key(7), "q", 20, 100).limit(), 21);
}

#[test]
fn a_slice_whose_cursor_would_be_too_long_is_refused_where_it_needs_one() {
    let keyset = notes();
    let long = || "a".repeat(732);
    let refused = keyset.slice(vec![long(), long(), long()], |row| (row.clone(),));
    assert_eq!(refused, Err(CursorError::Long));
    // The last page makes no cursor, so its rows' values are not held to
    // a cursor's length.
    let last = keyset.slice(vec![long(), long()], |row| (row.clone(),));
    assert_eq!(last.map(|slice| slice.next), Ok(None));
}

#[test]
fn each_cursor_error_has_its_kind_and_says_what_went_wrong() {
    for (error, kind, said) in [
        (
            CursorError::Long,
            "long",
            "the cursor is longer than a cursor is",
        ),
        (
            CursorError::Unreadable,
            "unreadable",
            "the cursor is not one that was handed out",
        ),
        (
            CursorError::Forged,
            "forged",
            "the cursor was changed, or was made for another query",
        ),
        (
            CursorError::Unfit,
            "unfit",
            "the cursor's values are not those the query is ordered by",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("sql.cursor.{kind}")
        );
        assert!(error.source().is_none());
    }
}

#[test]
fn a_keyset_shows_no_key_and_no_cursor_shows_one() {
    let shown = format!("{:?}", Keyset::new(key(0x5a), "notes by id", 2, 100));
    assert!(shown.contains("notes by id"), "{shown}");
    assert!(!shown.contains("90"), "{shown}");
    assert!(!shown.to_lowercase().contains("5a"), "{shown}");
}
