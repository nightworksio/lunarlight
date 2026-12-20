use lunarlight_testkit::FakeRandom;

use super::*;

#[test]
fn an_id_is_32_drawn_bytes_in_base64url_and_never_prints() {
    let id = SessionId::draw(&FakeRandom::of([0xfb; ID_BYTES])).unwrap();
    assert_eq!(id.expose(), "-_v7".repeat(10) + "-_s");
    assert_eq!(format!("{id:?}"), "SessionId([REDACTED])");
    assert_eq!(id.to_string(), "[REDACTED]");
    assert_ne!(
        SessionId::draw(&FakeRandom::seeded(1)).unwrap(),
        SessionId::draw(&FakeRandom::seeded(2)).unwrap()
    );
}

#[test]
fn no_id_is_made_where_no_random_bytes_are_drawn() {
    let refused = SessionId::draw(&FakeRandom::of([0; ID_BYTES - 1])).unwrap_err();
    assert_eq!(refused.kind(), "unrandom");
}

#[test]
fn a_key_is_the_ids_sha256_written_one_way() {
    let id = SessionId::draw(&FakeRandom::seeded(3)).unwrap();
    let key = id.key();
    assert_eq!(key, SessionKey::of(id.expose()));
    let written = key.to_string();
    assert_eq!(written, format!("{KEY_PREFIX}{}", key.hex()));
    assert_eq!(key.hex().len(), 64);
    assert_eq!(SessionKey::read(&written), Ok(key));
    assert_eq!(format!("{key:?}"), format!("SessionKey({written})"));
    assert_ne!(SessionKey::of("another"), key);
    for unread in [
        written.to_uppercase(),
        key.hex(),
        written[..written.len() - 1].to_owned(),
        format!("{written}0"),
    ] {
        assert_eq!(SessionKey::read(&unread).unwrap_err().kind(), "bad_key");
    }
}

#[test]
fn a_form_token_is_drawn_as_an_id_is_and_never_prints() {
    let token = FormToken::draw(&FakeRandom::of([0xfb; ID_BYTES])).unwrap();
    assert_eq!(token.expose(), "-_v7".repeat(10) + "-_s");
    assert_eq!(format!("{token:?}"), "FormToken([REDACTED])");
    assert_eq!(token.to_string(), "[REDACTED]");
    let refused = FormToken::draw(&FakeRandom::of([0; ID_BYTES - 1])).unwrap_err();
    assert_eq!(refused.kind(), "unrandom");
    let kept = FormToken::kept(token.expose().to_owned());
    assert_eq!(kept, token);
    assert!(kept.form(Some(token.expose())).holds());
    assert!(!kept.form(Some("another")).holds());
    assert!(!kept.form(None).holds());
    assert!(!FormToken::kept(String::new()).form(Some("")).holds());
}
