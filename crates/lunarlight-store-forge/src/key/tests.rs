use super::*;

#[test]
fn a_key_is_a_path_and_read_back_from_it() {
    for (root, parts, written) in [
        ("", &["a"][..], "_a/value"),
        ("state", &["a", "b-c_d", "09"], "state/_a/_b-c_d/_09/value"),
        ("a/b", &["A.b", "x/y", ""], "a/b/_%41%2Eb/_x%2Fy/_/value"),
        (
            "",
            &["%", "~", " ", ".", ".."],
            "_%25/_%7E/_%20/_%2E/_%2E%2E/value",
        ),
        ("", &["é", "value", "_"], "_%C3%A9/_value/__/value"),
    ] {
        let parts: Vec<String> = parts.iter().map(|&part| part.to_owned()).collect();
        assert_eq!(path(root, &parts).unwrap(), written);
        assert_eq!(key_of(root, written), Some(parts));
    }
}

#[test]
fn a_directory_is_of_the_parts_given() {
    assert_eq!(directory("", &[]).unwrap(), "");
    assert_eq!(directory("s", &[]).unwrap(), "s");
    assert_eq!(directory("", &["a".to_owned()]).unwrap(), "_a");
    assert_eq!(
        directory("s", &["a".to_owned(), "B".to_owned()]).unwrap(),
        "s/_a/_%42"
    );
}

#[test]
fn a_key_of_no_part_or_too_long_a_part_is_refused() {
    let refused = path("", &[]).unwrap_err();
    assert_eq!(refused.reason(), "a key has at least one part");
    let longest = "a".repeat(254);
    assert_eq!(
        path("", std::slice::from_ref(&longest)).unwrap().len(),
        255 + 6
    );
    let refused = path("", &[format!("{longest}a")]).unwrap_err();
    assert!(
        refused.reason().contains("255 bytes"),
        "{}",
        refused.reason()
    );
    assert!(directory("", &["/".repeat(85)]).is_err());
    assert!(directory("", &["/".repeat(84)]).is_ok());
}

#[test]
fn a_file_another_wrote_is_no_key() {
    for (root, path) in [
        ("", "value"),
        ("", "_a"),
        ("", "_a/other"),
        ("", "a/value"),
        ("", "_A/value"),
        ("", "_%61/value"),
        ("", "_%2e/value"),
        ("", "_%2/value"),
        ("", "_%/value"),
        ("", "_%G0/value"),
        ("", "_%0G/value"),
        ("", "_%FF/value"),
        ("", "_a.b/value"),
        ("s", "_a/value"),
        ("s", "st/_a/value"),
        ("s", "s/value"),
        ("s", "s_a/value"),
    ] {
        assert_eq!(key_of(root, path), None, "{root} {path}");
    }
    assert_eq!(key_of("s", "s/_a/value"), Some(vec!["a".to_owned()]));
}

#[test]
fn a_stamp_s_mark_is_beside_the_value_and_no_key_s() {
    let at = path("s", &["a".to_owned()]).unwrap();
    let marked = mark(&at, "0f");
    assert_eq!(marked, "s/_a/stamp-0f");
    assert_eq!(key_of("s", &marked), None);
    assert_eq!(mark("value", "0f"), "stamp-0f");
}

#[test]
fn a_path_the_store_takes_is_its_directory_one_above_it_and_a_part_s() {
    for (root, path, held) in [
        ("", "_a", true),
        ("", "_a/value", true),
        ("", "README.md", false),
        ("", "a/_b", false),
        ("s/kv", "s", true),
        ("s/kv", "s/kv", true),
        ("s/kv", "s/kv/_a/value", true),
        ("s/kv", "s/kv/_", true),
        ("s/kv", "s/kv/README.md", false),
        ("s/kv", "s/README.md", false),
        ("s/kv", "README.md", false),
        ("s/kv", "s/k", false),
        ("s/kv", "s/kva/_a", false),
        ("s/kv", "s/kv2", false),
        ("s/kv", "_a", false),
    ] {
        assert_eq!(taken(root, path), held, "{root} {path}");
    }
}
