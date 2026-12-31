use super::*;

#[test]
fn a_comment_is_blanked_byte_for_byte_and_its_line_s_end_is_kept() {
    let text = "{ // é\n\"a\": /* x\r\ny */ 1 }";
    let plain = blanked(text);
    assert_eq!(plain, "{      \n\"a\":     \r\n     1 }");
    assert_eq!(plain.len(), text.len());
}

#[test]
fn what_a_text_holds_is_never_taken_for_a_comment_or_a_comma() {
    let text = r#"{"a": "// no, /* no */ ,]", "b": "\"//", "c": "\\",}"#;
    assert_eq!(
        blanked(text),
        r#"{"a": "// no, /* no */ ,]", "b": "\"//", "c": "\\" }"#
    );
}

#[test]
fn a_comma_before_a_closing_bracket_is_blanked_past_comments_between() {
    let text = "[1, 2, /* last */\n]";
    assert_eq!(blanked(text), "[1, 2            \n]");
    assert_eq!(blanked("{\"a\": [1,],}"), "{\"a\": [1 ] }");
    // A comma between two values is kept, and one with nothing after it.
    assert_eq!(blanked("[1,2],"), "[1,2],");
}

#[test]
fn a_comment_left_open_runs_to_the_end() {
    assert_eq!(blanked("1 /* open"), "1        ");
    assert_eq!(blanked("1 // open"), "1        ");
}

#[test]
fn a_refusal_of_json_is_at_its_place_in_the_file() {
    let Err(WranglerError::Json(error)) = JsonFile::read(&blanked("// one\n{\"a\": }")) else {
        panic!("the file is refused");
    };
    assert_eq!(error.line(), 2);
}

#[test]
fn a_refusal_of_toml_is_toml_s() {
    let Err(error) = TomlFile::read("a = \n") else {
        panic!("the file is refused");
    };
    assert_eq!(error.kind(), "toml");
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn a_slash_or_a_star_alone_opens_or_closes_no_comment() {
    assert_eq!(blanked("1/2"), "1/2");
    assert_eq!(blanked("/* a * b */1"), "           1");
}

#[test]
fn a_json_file_is_walked_into_its_objects_and_arrays_alone() {
    let file = JsonFile::read(r#"{"a": [{"b": "c"}, 2], "d": "e"}"#).unwrap();
    let path = |steps: &[&str]| {
        steps
            .iter()
            .map(|&step| step.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(file.text(&path(&["a", "0", "b"])), Some("c".to_owned()));
    // A step into a text, or past an array's end, reaches nothing.
    assert!(!file.is_set(&path(&["d", "x"])));
    assert!(!file.is_set(&path(&["a", "2"])));
    assert!(!file.is_set(&path(&["a", "x"])));
    assert_eq!(file.items(&path(&["a"])), Some(2));
    assert_eq!(file.items(&path(&["d"])), None);
    assert_eq!(file.keys(&path(&["a", "0"])), Some(vec!["b".to_owned()]));
    assert_eq!(file.keys(&path(&["a"])), None);
}
