use super::*;
use crate::{Document, Limits};

fn read(bytes: &[u8]) -> Document<'_> {
    Document::read(bytes, Limits::new()).unwrap()
}

#[test]
fn an_integer_is_held_whole_from_its_least_to_its_greatest() {
    let least = Integer::negative(u64::MAX);
    assert!(least.is_negative());
    assert_eq!(least.to_i128(), -(1_i128 << 64));
    assert_eq!(least.to_i64(), None);
    assert_eq!(least.to_string(), "-18446744073709551616");
    let greatest = Integer::unsigned(u64::MAX);
    assert!(!greatest.is_negative());
    assert_eq!(greatest.to_i128(), i128::from(u64::MAX));
    assert_eq!(greatest.to_i64(), None);
    assert_eq!(greatest.to_string(), "18446744073709551615");
}

#[test]
fn an_integer_is_an_i64_where_one_holds_it() {
    assert_eq!(Integer::negative(0).to_i64(), Some(-1));
    assert_eq!(Integer::negative(6).to_i64(), Some(-7));
    assert_eq!(
        Integer::negative(i64::MAX.unsigned_abs()).to_i64(),
        Some(i64::MIN)
    );
    assert_eq!(Integer::negative(1 << 63).to_i64(), None);
    assert_eq!(Integer::unsigned(1 << 63).to_i64(), None);
    assert_eq!(Integer::unsigned(257).to_i64(), Some(257));
    assert_eq!(Integer::unsigned(0).to_string(), "0");
}

#[test]
fn each_item_answers_as_what_it_is_and_as_nothing_else() {
    // [1, h'02', "c", false, null, [], {}]
    let bytes = [0x87, 0x01, 0x41, 0x02, 0x61, 0x63, 0xf4, 0xf6, 0x80, 0xa0];
    let document = read(&bytes);
    let items: Vec<Item<'_>> = document.root().array().unwrap().collect();
    assert_eq!(items.len(), 7);
    let [one, two, c, no, nothing, empty, none] = items.as_slice() else {
        panic!("seven items");
    };
    assert_eq!(one.integer().and_then(Integer::to_i64), Some(1));
    assert_eq!(two.bytes(), Some(&[2_u8][..]));
    assert_eq!(c.text(), Some("c"));
    assert_eq!(no.boolean(), Some(false));
    assert!(nothing.is_null());
    assert_eq!(empty.array().map(|items| items.len()), Some(0));
    assert_eq!(none.map().map(|entries| entries.len()), Some(0));
    for item in &items {
        let answers = [
            item.integer().is_some(),
            item.bytes().is_some(),
            item.text().is_some(),
            item.array().is_some(),
            item.map().is_some(),
            item.boolean().is_some(),
            item.is_null(),
        ];
        assert_eq!(answers.iter().filter(|answer| **answer).count(), 1);
    }
    assert!(matches!(c.value(), Value::Text("c")));
    assert_eq!(document.root().raw(), bytes);
    assert_eq!(c.raw(), [0x61, 0x63]);
}

#[test]
fn a_map_is_looked_up_by_an_integer_or_a_text_key() {
    // {1: 2, 3: -7, -1: 1, "fmt": "none"}
    let bytes = [
        0xa4, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x63, 0x66, 0x6d, 0x74, 0x64, 0x6e, 0x6f, 0x6e,
        0x65,
    ];
    let document = read(&bytes);
    let map = document.root().map().unwrap();
    assert_eq!(map.len(), 4);
    let integer = |key| {
        map.integer(key)
            .and_then(|value| value.integer())
            .and_then(Integer::to_i64)
    };
    assert_eq!(integer(1), Some(2));
    assert_eq!(integer(3), Some(-7));
    assert_eq!(integer(-1), Some(1));
    assert_eq!(integer(2), None);
    assert_eq!(map.text("fmt").and_then(|value| value.text()), Some("none"));
    assert!(map.text("attStmt").is_none());
    assert!(map.integer(0).is_none());
    let keys: Vec<Vec<u8>> = map.map(|(key, _)| key.raw().to_vec()).collect();
    assert_eq!(keys, [vec![0x01], vec![0x03], vec![0x20], b"cfmt".to_vec()]);
}

#[test]
fn items_inside_items_are_passed_over_whole() {
    // [[1, [2]], {"a": [3]}, 4]
    let bytes = [
        0x83, 0x82, 0x01, 0x81, 0x02, 0xa1, 0x61, 0x61, 0x81, 0x03, 0x04,
    ];
    let document = read(&bytes);
    let items: Vec<Vec<u8>> = document
        .root()
        .array()
        .unwrap()
        .map(|item| item.raw().to_vec())
        .collect();
    assert_eq!(
        items,
        [
            vec![0x82, 0x01, 0x81, 0x02],
            vec![0xa1, 0x61, 0x61, 0x81, 0x03],
            vec![0x04]
        ]
    );
    let mut array = document.root().array().unwrap();
    assert_eq!(array.size_hint(), (3, Some(3)));
    array.by_ref().for_each(drop);
    assert!(array.next().is_none());
    let map = document
        .root()
        .array()
        .unwrap()
        .nth(1)
        .unwrap()
        .map()
        .unwrap();
    assert_eq!(map.size_hint(), (1, Some(1)));
    assert_eq!(
        map.text("a").map(|value| value.raw().to_vec()),
        Some(vec![0x81, 0x03])
    );
}

#[test]
fn an_item_no_node_is_holds_nothing() {
    let item = Item::at(&[], &[], 3);
    assert!(item.is_null());
    assert_eq!(item.raw(), b"");
}
