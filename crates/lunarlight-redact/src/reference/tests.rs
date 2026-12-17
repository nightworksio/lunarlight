//! The names of secrets.

use super::*;

#[test]
fn a_name_is_words_of_capitals_or_of_digits_joined_by_underscores() {
    for name in [
        "A",
        "TOKEN",
        "SERVER_TOKEN",
        "S3_KEY",
        "DISCORD_2_WEBHOOK",
        "OAUTH2",
        "ABCDEFGHIJKLMNO",
        "ABCDEFGHIJKLMN5",
        "V_1234567890",
        "ZONE_Z9",
    ] {
        assert!(is_reference(name.as_bytes()), "{name}");
    }
    for value in [
        "",
        "token",
        "Token",
        "SERVER_token",
        "2FA_KEY",
        "2_KEY",
        "_TOKEN",
        "TOKEN_",
        "SERVER__TOKEN",
        "SERVER-TOKEN",
        "SERVER.TOKEN",
        "S3K",
        "JBSWY3DPEHPK3PXP",
        "ABCDEFGHIJKLMNOP",
        "ABCDEFGHIJKLMNO5",
        "A_1234567890123456",
        "SERVER TOKEN",
        "S3/",
        "S3:",
        "S[",
    ] {
        assert!(!is_reference(value.as_bytes()), "{value}");
    }
}

#[test]
fn a_name_is_at_most_sixty_four_bytes() {
    let words = |count: usize| vec!["ABCDEFG"; count].join("_");
    // Eight words of seven and the seven between them are 63.
    let longest = format!("{}A", words(8));
    assert_eq!(longest.len(), MOST_BYTES);
    assert!(is_reference(longest.as_bytes()));
    let longer = format!("{}_A", words(8));
    assert!(!is_reference(longer.as_bytes()));
}

#[test]
fn a_name_is_read_as_text_or_as_bytes() {
    assert!(is_reference("SERVER_TOKEN"));
    assert!(is_reference(String::from("SERVER_TOKEN")));
    assert!(!is_reference(b"SERVER_token"));
}
