use super::*;
use crate::{Limits, Scalar};

fn read_in(text: &str) -> Yaml {
    Yaml::read(text, &Options::new()).unwrap()
}

#[test]
fn a_file_is_read_once_and_edited_one_edit_after_another() {
    let text = "# kept\nhosts:\n  - a\nport: 80\n";
    let mut yaml = read_in(text);
    yaml.set(&["port"], Scalar::Integer(81)).unwrap();
    yaml.push(&["hosts"], Scalar::Text("b")).unwrap();
    yaml.insert_at(&["hosts"], 0, Scalar::Text("z")).unwrap();
    yaml.remove_at(&["hosts"], 1).unwrap();
    yaml.put(&["service", "url"], Scalar::Text("http://b"))
        .unwrap();
    let edited = "# kept\nhosts:\n  - z\n  - b\nport: 81\nservice:\n  url: http://b\n";
    assert_eq!(yaml.text(), edited);
    assert_eq!(yaml.original(), text);
    // The document is the one the edits left.
    assert_eq!(yaml.get(&["hosts", "1"]).and_then(Node::as_str), Some("b"));
    let url = yaml.get(&[String::from("service"), String::from("url")]);
    assert_eq!(url.and_then(Node::as_str), Some("http://b"));
    assert_eq!(yaml.get(&["port"]).and_then(Node::as_i64), Some(81));
}

#[test]
fn a_refused_edit_leaves_the_file_as_it_was() {
    let mut yaml = read_in("a: [1]\n");
    let refused = yaml.set(&["b"], Scalar::Null).unwrap_err();
    assert_eq!((refused.reason(), refused.at()), (Kind::NoPath, 0));
    assert_eq!(
        yaml.push(&["a", "0"], Scalar::Null).unwrap_err().reason(),
        Kind::Mismatch
    );
    assert_eq!(
        yaml.remove_at(&["a"], 1).unwrap_err().reason(),
        Kind::NoPath
    );
    assert_eq!(
        yaml.insert_at(&["a"], 2, Scalar::Null)
            .unwrap_err()
            .reason(),
        Kind::NoPath
    );
    assert_eq!(
        yaml.put(&["a", "b"], Scalar::Null).unwrap_err().reason(),
        Kind::Mismatch
    );
    assert_eq!(yaml.text(), "a: [1]\n");
    assert_eq!(yaml.get(&["a", "0"]).and_then(Node::as_i64), Some(1));
}

#[test]
fn a_file_that_holds_no_document_is_given_one_by_a_key_put() {
    let mut yaml = read_in("# a");
    assert!(yaml.document().is_none());
    assert!(yaml.get::<&str>(&[]).is_none());
    let empty = |error: Error| (error.reason(), error.at());
    let none = Err((Kind::Empty, 3));
    assert_eq!(yaml.set(&["a"], Scalar::Null).map_err(empty), none);
    assert_eq!(yaml.push(&["a"], Scalar::Null).map_err(empty), none);
    assert_eq!(yaml.insert_at(&["a"], 0, Scalar::Null).map_err(empty), none);
    assert_eq!(yaml.remove_at(&["a"], 0).map_err(empty), none);
    // The empty path names the document's own value, which is not there.
    assert_eq!(yaml.put::<&str>(&[], Scalar::Null).map_err(empty), none);
    yaml.put(&["a"], Scalar::Integer(1)).unwrap();
    assert_eq!(yaml.text(), "# a\na: 1\n");
    assert_eq!(yaml.get(&["a"]).and_then(Node::as_i64), Some(1));
    assert_eq!(yaml.document().map(Document::len), Some(2));
}

#[test]
fn a_text_the_reader_refuses_is_refused_by_why() {
    let refused = |text| Yaml::read(text, &Options::new()).unwrap_err().reason();
    assert_eq!(refused("["), Kind::Syntax);
    assert_eq!(refused("a: 1\n---\nb: 2\n"), Kind::Documents);
    let small = Options::new().limits(Limits::default().bytes(4).depth(4));
    let refused = Yaml::read("a: 1\n", &small).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooLarge { limit: 4 });
}

#[test]
fn every_edit_is_held_to_the_options_the_file_was_read_within() {
    let options = Options::new().limits(Limits::default().bytes(8).depth(4));
    let mut yaml = Yaml::read("a: 1\n", &options).unwrap();
    let refused = yaml.set(&["a"], Scalar::Text("longer")).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooLarge { limit: 8 });
    yaml.set(&["a"], Scalar::Text("ab")).unwrap();
    assert_eq!(yaml.text(), "a: ab\n");
}

#[test]
fn a_value_is_found_by_its_path_through_aliases() {
    let yaml = read_in("a: &x [1, {b: 2}]\nc: *x\n");
    let found = |path: &[&str]| yaml.get(path).and_then(Node::as_i64);
    assert_eq!(found(&["a", "1", "b"]), Some(2));
    assert_eq!(found(&["c", "0"]), Some(1));
    assert_eq!(found(&["a", "01"]), None);
    assert_eq!(found(&["a", "x"]), None);
    assert_eq!(found(&["a", "2"]), None);
    assert_eq!(found(&["a", "0", "b"]), None);
    assert_eq!(found(&["d"]), None);
    let root = yaml.get::<&str>(&[]).map(|root| root.value().kind());
    assert_eq!(root, Some("mapping"));
}

#[test]
fn a_file_shows_how_many_values_it_holds_and_not_what_they_say() {
    let yaml = read_in("a: secret\n");
    assert_eq!(format!("{yaml:?}"), "Yaml { values: 2, .. }");
    assert_eq!(format!("{:?}", read_in("")), "Yaml { values: 0, .. }");
}

#[test]
fn two_files_are_the_same_where_their_texts_and_options_are() {
    let one = read_in("a: 1\n");
    assert_eq!(one, one.clone());
    assert_ne!(one, read_in("a: 2\n"));
    assert_ne!(
        one,
        Yaml::read("a: 1\n", &Options::new().tags(true)).unwrap()
    );
    let mut edited = read_in("a: 2\n");
    edited.set(&["a"], Scalar::Integer(1)).unwrap();
    assert_eq!(one, edited, "whatever text it was read from");
}
