use lunarlight_testkit::FakeRandom;

use super::*;

#[test]
fn a_token_never_prints() {
    let token = Token::new(Secret::new("e30.e30.AA".to_owned()));
    assert_eq!(format!("{token:?}"), "Token([REDACTED])");
    assert_eq!(token.to_string(), "[REDACTED]");
    assert_eq!(token.expose(), "e30.e30.AA");
    assert_eq!(token.hash(), Hash::of("e30.e30.AA"));
}

#[test]
fn a_random_token_is_32_drawn_bytes_in_base64url() {
    let token = Token::random(&FakeRandom::of([0xfb; RANDOM_BYTES])).unwrap();
    assert_eq!(token.expose(), "-_v7".repeat(10) + "-_s");
    assert_eq!(token.expose().len(), 43);
    assert_ne!(
        Token::random(&FakeRandom::seeded(1)).unwrap(),
        Token::random(&FakeRandom::seeded(2)).unwrap()
    );
}

#[test]
fn no_token_is_made_where_no_random_bytes_are_drawn() {
    let refused = Token::random(&FakeRandom::of([0; RANDOM_BYTES - 1])).unwrap_err();
    assert_eq!(refused.kind(), "unrandom");
}
