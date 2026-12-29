use super::*;

impl Members {
    /// These, with the member `name` of `value` added, for a test that
    /// chains them.
    fn with(mut self, name: &str, value: &str) -> Result<Self, MemberError> {
        self.add(name, value)?;
        Ok(self)
    }
}

#[test]
fn a_refused_member_leaves_the_members_as_they_were() {
    let mut held = Members::default().with("errors", "1").unwrap();
    for (name, value) in [("errors", "2"), ("1st", "1"), ("type", "1"), ("json", "{")] {
        assert!(held.add(name, value).is_err(), "{name}");
        assert_eq!(held.each().collect::<Vec<_>>(), [("errors", "1")]);
    }
    assert_eq!(held.add("fields", "[]"), Ok(()));
    assert_eq!(held.each().count(), 2);
}

/// The kind of the refusal of the member `name` of `value` by `held`.
fn refused(held: Members, name: &str, value: &str) -> &'static str {
    held.with(name, value).unwrap_err().kind()
}

/// Members of the names `names`, each of the value `1`.
fn of(names: &[&str]) -> Members {
    names.iter().fold(Members::default(), |held, name| {
        held.with(name, "1").unwrap()
    })
}

#[test]
fn members_are_kept_in_the_order_they_were_given_without_the_whitespace_around() {
    let held = Members::default()
        .with("zebra", " [1, 2]\n")
        .unwrap()
        .with("apple", "\t{\"a\" : 1}\r")
        .unwrap();
    let each: Vec<(&str, &str)> = held.each().collect();
    assert_eq!(each, [("zebra", "[1, 2]"), ("apple", "{\"a\" : 1}")]);
    assert_eq!(Members::default().each().count(), 0);
}

#[test]
fn a_name_is_a_letter_and_then_letters_digits_and_underscores() {
    let (longest, long) = ("n".repeat(64), "n".repeat(65));
    for name in ["a", "Z", "errors", "field_errors_2", "a_", longest.as_str()] {
        assert!(Members::default().with(name, "1").is_ok(), "{name}");
    }
    let refused_names = [
        "",
        "1st",
        "_a",
        "a-b",
        "a b",
        "a.b",
        "érrors",
        "errörs",
        "a\u{0}",
        long.as_str(),
    ];
    for name in refused_names {
        assert_eq!(refused(Members::default(), name, "1"), "name", "{name}");
    }
}

#[test]
fn a_name_the_document_writes_itself_is_reserved() {
    for name in RESERVED {
        assert_eq!(refused(Members::default(), name, "1"), "reserved", "{name}");
    }
    assert!(Members::default().with("Type", "1").is_ok());
    assert!(Members::default().with("types", "1").is_ok());
}

#[test]
fn a_name_is_given_once_and_a_problem_holds_so_many() {
    assert_eq!(refused(of(&["a", "b"]), "a", "2"), "repeated");
    assert_eq!(refused(of(&["a", "b"]), "b", "1"), "repeated");
    let names: Vec<String> = (0..MOST_MEMBERS).map(|at| format!("m{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (last, before) = names.split_last().unwrap();
    assert_eq!(of(before).with(last, "1").unwrap().each().count(), 16);
    assert_eq!(refused(of(&names), "one_more", "1"), "too_many");
    assert_eq!(refused(of(&names), "m3", "1"), "repeated");
}

#[test]
fn a_value_is_bounded_in_bytes_once_the_whitespace_around_it_is_gone() {
    let at = format!("\"{}\"", "a".repeat(MOST_MEMBER_BYTES - 2));
    assert_eq!(at.len(), MOST_MEMBER_BYTES);
    assert!(Members::default().with("text", &at).is_ok());
    assert!(
        Members::default()
            .with("text", &format!("  {at}\n"))
            .is_ok()
    );
    let over = format!("\"{}\"", "a".repeat(MOST_MEMBER_BYTES - 1));
    assert_eq!(refused(Members::default(), "text", &over), "too_long");
    let unread = "[".repeat(MOST_MEMBER_BYTES + 1);
    assert_eq!(refused(Members::default(), "text", &unread), "too_long");
}

#[test]
fn a_value_nests_no_deeper_than_it_may() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert!(Members::default().with("nested", &nested(32)).is_ok());
    assert_eq!(
        refused(Members::default(), "nested", &nested(33)),
        "too_deep"
    );
    let unread = "{".repeat(33);
    assert_eq!(refused(Members::default(), "nested", &unread), "too_deep");
}

#[test]
fn depth_counts_arrays_and_objects_outside_strings() {
    assert_eq!(deepest("1"), 0);
    assert_eq!(deepest("[]"), 1);
    assert_eq!(deepest(r#"{"a":[{}]}"#), 3);
    assert_eq!(deepest("[[1],[[2]],[3]]"), 3);
    assert_eq!(deepest(r#""[[[{{{""#), 0);
    assert_eq!(deepest(r#"["a\"[[","b\\",[1]]"#), 2);
    assert_eq!(deepest(r#"["\\\"[["]"#), 1);
    assert_eq!(
        deepest("]]][["),
        2,
        "what closes nothing takes nothing back"
    );
    assert_eq!(deepest("}[{"), 2);
}

#[test]
fn a_value_is_one_json_value() {
    for value in [
        "1",
        "-1.5e3",
        "\"a\"",
        "null",
        "true",
        "[]",
        "{}",
        r#"{"a":1,"a":2}"#,
    ] {
        assert!(Members::default().with("value", value).is_ok(), "{value}");
    }
    for value in [
        "",
        " \n",
        "{",
        "1 2",
        "'a'",
        r#"{"a":}"#,
        "[1,]",
        "nul",
        "01",
        "\"a\tb\"",
        "{1:2}",
        "NaN",
    ] {
        assert_eq!(
            refused(Members::default(), "value", value),
            "json",
            "{value}"
        );
    }
}

#[test]
fn a_member_is_refused_by_the_first_reason_that_holds() {
    assert_eq!(refused(Members::default(), "1st", "{"), "name");
    assert_eq!(refused(Members::default(), "type", "{"), "reserved");
    assert_eq!(refused(of(&["a"]), "a", "{"), "repeated");
    let deep_and_long = "[".repeat(MOST_MEMBER_BYTES + 1);
    assert_eq!(refused(Members::default(), "a", &deep_and_long), "too_long");
    assert_eq!(
        refused(Members::default(), "a", &"[".repeat(33)),
        "too_deep"
    );
}

#[test]
fn members_show_their_names_and_never_a_value() {
    let held = Members::default()
        .with("token", "\"hunter2\"")
        .unwrap()
        .with("errors", "[]")
        .unwrap();
    assert_eq!(format!("{held:?}"), r#"["token", "errors"]"#);
}

#[test]
fn a_refusal_names_its_reason_in_one_word_and_in_a_sentence() {
    let every = [
        (MemberError::Name, "name"),
        (MemberError::Reserved, "reserved"),
        (MemberError::Repeated, "repeated"),
        (MemberError::TooMany, "too_many"),
        (MemberError::TooLong, "too_long"),
        (MemberError::TooDeep, "too_deep"),
        (MemberError::Json, "json"),
    ];
    let mut sentences = Vec::new();
    for (error, kind) in every {
        assert_eq!(error.kind(), kind);
        let sentence = error.to_string();
        assert!(sentence.contains("extension member"), "{sentence}");
        assert!(!sentences.contains(&sentence), "{sentence}");
        sentences.push(sentence);
    }
    assert_eq!(
        MemberError::Json.to_string(),
        "the value of an extension member is not one JSON value"
    );
}

#[test]
fn a_refusal_says_its_message_in_no_language_too() {
    let said = lunarlight_said::Says::said(&MemberError::TooMany).json();
    assert_eq!(said, r#"{"id":"problem.member.too_many","arguments":{}}"#);
}
