use super::*;

#[test]
fn the_pads_of_an_aligned_group_stop_once_they_pass_the_bytes() {
    let text = "<?php return [\n    'a'  => 'x',\n    'bb' => 'y',\n    'c'  => 'z',\n];";
    let root = super::super::read::read(text).unwrap();
    let pads = |most| {
        Edit::new(text, &root, most)
            .realigned(&root, 0..3, 12, None)
            .into_iter()
            .map(|(range, with)| (range, with.len()))
            .collect::<Vec<_>>()
    };
    let all = pads(usize::MAX);
    assert_eq!(all.len(), 3);
    let first = all[0].1;
    // A pad is written while those before it are no longer than the
    // bytes, as long as them included.
    assert_eq!(pads(first - 1), all[..1]);
    assert_eq!(pads(first), all[..2]);
}

/// `text` once `edit` is made to it, as the file reads it back.
fn edited(text: &str, edit: impl FnOnce(&Edit<'_>) -> Result<Option<String>, Error>) -> String {
    let root = super::super::read::read(text).unwrap();
    edit(&Edit::new(text, &root, usize::MAX)).unwrap().unwrap()
}

fn x() -> Value {
    Value::Text("x".to_owned())
}

#[test]
fn an_element_added_before_others_moves_no_key_php_gave_them() {
    let cases = [
        ("['a', 'b']", 0, "2", "[2 => 'x', 0 => 'a', 1 => 'b']"),
        ("['a', 'b']", 1, "2", "['a', 2 => 'x', 1 => 'b']"),
        ("['a', 'b']", 0, "k", "['k' => 'x', 'a', 'b']"),
        ("[3 => 'a', 'b']", 1, "k", "[3 => 'a', 'k' => 'x', 'b']"),
        (
            "['a', 7 => 'b', 'c']",
            0,
            "3",
            "[3 => 'x', 0 => 'a', 7 => 'b', 'c']",
        ),
        ("[K => 'a', 'b']", 0, "9", "[9 => 'x', K => 'a', 'b']"),
        ("['a']", 1, "1", "['a', 'x']"),
    ];
    for (array, index, key, want) in cases {
        let text = format!("<?php return {array};");
        let made = edited(&text, |edit| edit.insert(&[], Some(index), key, &x()));
        assert_eq!(made, format!("<?php return {want};"), "{array} at {index}");
    }
}

#[test]
fn a_rename_moves_no_key_php_gave_the_elements_after_it() {
    let cases = [
        ("['x', 'y']", "0", "k", "['k' => 'x', 1 => 'y']"),
        ("['x', 'y', 'z']", "1", "5", "['x', 5 => 'y', 2 => 'z']"),
        ("[4 => 'x', 'y']", "4", "9", "[9 => 'x', 5 => 'y']"),
        ("[4 => 'x', 'y']", "4", "3", "[3 => 'x', 5 => 'y']"),
        ("['x', 'y']", "1", "k", "['x', 'k' => 'y']"),
    ];
    for (array, from, to, want) in cases {
        let text = format!("<?php return {array};");
        let made = edited(&text, |edit| edit.rename(&[from], to));
        assert_eq!(
            made,
            format!("<?php return {want};"),
            "{array}: {from} to {to}"
        );
    }
}

#[test]
fn taking_out_a_keyed_element_moves_no_key_and_a_list_closes_up() {
    let cases = [
        ("[5 => 'a', 'b']", "5", "[6 => 'b']"),
        (
            "[5 => 'a', 'b', 9 => 'c', 'd']",
            "5",
            "[6 => 'b', 9 => 'c', 'd']",
        ),
        ("[2 => 'a', 5 => 'b', 'c']", "2", "[5 => 'b', 'c']"),
        ("['a', 'b', 'c']", "0", "['b', 'c']"),
    ];
    for (array, step, want) in cases {
        let text = format!("<?php return {array};");
        let made = edited(&text, |edit| edit.remove(&[step]));
        assert_eq!(
            made,
            format!("<?php return {want};"),
            "{array} without {step}"
        );
    }
}
