use lunarlight_encoding::decode_base64;

use super::*;

fn password() -> Secret<String> {
    Secret::named("SMTP_PASSWORD", "hunter2")
}

fn decoded(line: &str, prefix: &str) -> Vec<u8> {
    let encoded = line
        .strip_prefix(prefix)
        .unwrap()
        .strip_suffix("\r\n")
        .unwrap();
    decode_base64(encoded).unwrap()
}

#[test]
fn plain_sends_both_in_its_first_line_and_shows_neither() {
    let auth = Auth::plain("sender", password()).unwrap();
    assert_eq!(auth.mechanism(), Mechanism::Plain);
    assert_eq!(auth.mechanism().name(), "PLAIN");
    assert_eq!(auth.username(), "sender");
    let first = auth.first();
    assert_eq!(
        decoded(&first.expose(), "AUTH PLAIN "),
        b"\0sender\0hunter2"
    );
    assert_eq!(first.redacted(), "AUTH PLAIN [REDACTED:SMTP_PASSWORD]\r\n");
    assert!(!format!("{auth:?}").contains("hunter2"));
    assert!(!format!("{first:?}").contains("aHVudGVy"));
}

#[test]
fn login_sends_its_user_name_and_its_password_each_on_a_line_of_its_own() {
    let auth = Auth::login("sender", password()).unwrap();
    assert_eq!(auth.mechanism().name(), "LOGIN");
    assert_eq!(auth.first().expose().as_str(), "AUTH LOGIN\r\n");
    assert_eq!(decoded(&auth.username_line().expose(), ""), b"sender");
    let password_line = auth.password_line();
    assert_eq!(decoded(&password_line.expose(), ""), b"hunter2");
    assert_eq!(password_line.redacted(), "[REDACTED:SMTP_PASSWORD]\r\n");
}

#[test]
fn xoauth2_sends_its_token_in_the_sasl_string_and_an_unnamed_secret_stays_unnamed() {
    let auth = Auth::xoauth2("sender@example.org", Secret::new("ya29.token")).unwrap();
    assert_eq!(auth.mechanism().name(), "XOAUTH2");
    let first = auth.first();
    assert_eq!(
        decoded(&first.expose(), "AUTH XOAUTH2 "),
        b"user=sender@example.org\x01auth=Bearer ya29.token\x01\x01"
    );
    assert_eq!(first.redacted(), "AUTH XOAUTH2 [REDACTED]\r\n");
}

#[test]
fn a_credential_its_mechanism_cannot_carry_is_refused() {
    let refused = |result: Result<Auth, Error>| result.unwrap_err().reason();
    assert_eq!(
        refused(Auth::plain("a\0b", password())),
        Kind::BadCredentials
    );
    assert_eq!(
        refused(Auth::plain("a", Secret::new("p\0w"))),
        Kind::BadCredentials
    );
    assert_eq!(refused(Auth::login("", password())), Kind::BadCredentials);
    assert_eq!(
        refused(Auth::login("a", Secret::new(""))),
        Kind::BadCredentials
    );
    assert_eq!(
        refused(Auth::xoauth2("a\x01", password())),
        Kind::BadCredentials
    );
    assert_eq!(
        refused(Auth::xoauth2("a", Secret::new("t\x01"))),
        Kind::BadCredentials
    );
    assert!(Auth::plain("", Secret::new("")).is_ok());
}
