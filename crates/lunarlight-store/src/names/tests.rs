use super::*;

fn key(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|&part| part.to_owned()).collect()
}

#[test]
fn a_key_is_written_and_read_back() {
    for (parts, written) in [
        (&["a"][..], "a~"),
        (&["a", "B-2", "c"], "a~B-2~c~"),
        (&["a/b", "~_", ".="], "a_2fb~_7e_5f~_2e_3d~"),
        (&["\u{e9}\n"], "_c3_a9_0a~"),
        (&["", ""], "~~"),
    ] {
        assert_eq!(name(&key(parts)).unwrap(), written);
        assert_eq!(read(written), Some(key(parts)));
    }
}

#[test]
fn a_key_has_parts_and_a_prefix_need_not() {
    let error = name(&[]).unwrap_err();
    assert_eq!(error.reason(), "a key has at least one part");
    assert_eq!(prefix(&[]), "");
    assert_eq!(prefix(&key(&["a", "b"])), "a~b~");
}

#[test]
fn an_item_of_another_is_no_key() {
    for name in ["", "a", "_~", "_2~", "_zz~", "_ff~", "_\u{e9}1~", "a~b"] {
        assert_eq!(read(name), None, "{name}");
    }
}

#[test]
fn a_name_written_otherwise_than_its_key_would_be_is_no_key() {
    // Each reads as a key whose name is another: `A~`, `_2f~`, `a~`, `_01~`.
    for name in ["_41~", "_2F~", "_61~", "_+1~"] {
        assert_eq!(read(name), None, "{name}");
    }
}
