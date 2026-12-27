use super::*;

fn checked(text: &str) -> Result<Credential, CredentialError> {
    Credential::new(Secret::new(text.to_owned()))
}

#[test]
fn a_credential_is_printable_ascii_and_spaces_within() {
    for text in [
        "a",
        "hunter2",
        "eyJhbGciOiJFUzI1NiJ9.e30.c2ln",
        "8e03978e-40d5-43e8-bc93-6894a57f9324",
        "!\"#~",
        "two words",
    ] {
        assert_eq!(checked(text).unwrap().secret().expose(), text);
    }
}

#[test]
fn a_credential_a_header_would_cut_or_read_otherwise_is_refused_where_it_goes_wrong() {
    for (text, kind, at) in [
        ("", CredentialKind::Empty, 0),
        ("hunter2\n", CredentialKind::Character, 7),
        ("hunter2\r\nX-Other: 1", CredentialKind::Character, 7),
        ("a\tb", CredentialKind::Character, 1),
        ("a\0", CredentialKind::Character, 1),
        ("a\u{7f}", CredentialKind::Character, 1),
        (" a", CredentialKind::Character, 0),
        ("a ", CredentialKind::Character, 1),
        (" ", CredentialKind::Character, 0),
        ("caf\u{e9}", CredentialKind::Character, 3),
        ("a\u{85}", CredentialKind::Character, 1),
    ] {
        let refused = checked(text).unwrap_err();
        assert_eq!((refused.reason(), refused.at()), (kind, at), "{text:?}");
        assert_eq!(refused.kind(), kind.name());
    }
}

#[test]
fn a_refusal_says_why_and_where_and_never_what() {
    let refused = checked("hunter2\n").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "a credential is printable ASCII and spaces, with no space at an end, at byte 7"
    );
    assert!(!format!("{refused:?}").contains("hunter2"));
    assert_eq!(
        checked("").unwrap_err().to_string(),
        "a credential is not empty, at byte 0"
    );
    assert_eq!(CredentialKind::Empty.name(), "empty");
    assert_eq!(CredentialKind::Character.name(), "character");
}

#[test]
fn a_credential_is_written_alone_or_under_its_scheme_and_shown_redacted() {
    let credential = Credential::new(Secret::named("TOKEN", "hunter2".to_owned())).unwrap();
    let alone = credential.value();
    assert_eq!(alone.expose().as_str(), "hunter2");
    assert_eq!(alone.redacted(), "[REDACTED:TOKEN]");
    let under = credential.under("Bearer");
    assert_eq!(under.expose().as_str(), "Bearer hunter2");
    assert_eq!(under.redacted(), "Bearer [REDACTED:TOKEN]");
    assert!(!format!("{credential:?}").contains("hunter2"));
}

#[test]
fn a_refusal_is_asked_of_a_text_as_new_would_refuse_it() {
    for text in ["a", "two words", "hunter2"] {
        assert_eq!(Credential::refusal(text), None, "{text:?}");
    }
    for text in ["", "hunter2\n", " a", "caf\u{e9}"] {
        assert_eq!(Credential::refusal(text), checked(text).err(), "{text:?}");
    }
}

#[test]
fn a_component_s_refusal_is_said_in_one_sentence_naming_nothing_of_it() {
    assert_eq!(
        Credential::REFUSED,
        "the credential is empty, or holds a character its header cannot carry as it is written"
    );
    let (what, means, todo) = Credential::EXPLAINED;
    assert_eq!(
        what,
        "A credential could not be carried in a header as it is."
    );
    assert_eq!(means, "No request carries it, so it is sent nowhere.");
    assert!(todo.starts_with("Give it as it was issued"), "{todo}");
}

/// A component says the refusal as a text or as a message, and either way
/// it is one sentence.
#[test]
fn a_component_s_refusal_is_the_same_as_a_message() {
    assert_eq!(Credential::refused().english(), Credential::REFUSED);
    let refused = Credential::refused();
    assert_eq!(
        lunarlight_said::Says::said(&refused).json(),
        r#"{"id":"http.credential.refused","arguments":{}}"#
    );
    let (what, means, todo) = Credential::explained();
    let said = (what.english(), means.english(), todo.english());
    assert_eq!(said, Credential::EXPLAINED);
}
