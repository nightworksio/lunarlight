use super::*;
use lunarlight_testkit::every_text;

fn entry<'k>(keys: &'k Keys, key: &str) -> Option<&'k str> {
    keys.written().nth(keys.position(key)?)
}

#[test]
fn a_key_is_found_however_it_is_spelled() {
    let keys = Keys::credentials();
    for key in [
        "client_secret",
        "Client-Secret",
        "clientSecret",
        "CLIENT SECRET",
    ] {
        assert_eq!(entry(&keys, key), Some("client_secret"), "{key}");
    }
}

#[test]
fn a_named_key_is_the_whole_key() {
    let keys = Keys::credentials();
    for key in ["client", "secret_santa", "mail.username", "tokens", ""] {
        assert_eq!(entry(&keys, key), None, "{key}");
    }
}

#[test]
fn a_credential_is_known_by_how_its_key_ends() {
    let keys = Keys::credentials();
    for (key, ending) in [
        ("DB_PASSWORD", "_password"),
        ("dbPassword", "_password"),
        ("db-password", "_password"),
        ("PGPASSWORD", "_password"),
        ("mail.passwd", "_passwd"),
        ("GITHUB_TOKEN", "_token"),
        ("AWS_SECRET_ACCESS_KEY", "_access_key"),
        ("stripe_secret_key", "_secret_key"),
        ("password", "password"),
    ] {
        assert_eq!(entry(&keys, key), Some(ending), "{key}");
    }
    for key in [
        "max_tokens",
        "csrf_token_name",
        "API_KEY_FILE",
        "public_key",
    ] {
        assert_eq!(entry(&keys, key), None, "{key}");
    }
}

#[test]
fn the_sets_hold_different_things_and_go_together() {
    let credentials = Keys::credentials();
    let private = Keys::private_content();
    assert_eq!(entry(&credentials, "file_name"), None);
    assert_eq!(entry(&private, "file_name"), Some("filename"));
    assert_eq!(entry(&private, "token"), None);

    let both = credentials.and(private);
    assert_eq!(entry(&both, "original-filename"), Some("original_filename"));
    assert_eq!(entry(&both, "token"), Some("token"));
}

#[test]
fn settings_are_read_by_the_words_in_their_names() {
    let keys = Keys::settings();
    assert_eq!(entry(&keys, "mail.password"), Some("pass"));
    assert_eq!(entry(&keys, "sync.relay_credentials"), Some("credential"));
    assert_eq!(entry(&keys, "APP_KEY"), Some("key"));
    assert_eq!(entry(&keys, "app.previous_keys"), Some("key"));
    assert_eq!(entry(&keys, "keyboard.layout"), Some("key"));
    assert_eq!(entry(&keys, "USER"), Some("user"));
    assert_eq!(entry(&keys, "SESSION_ID"), Some("session"));
    assert_eq!(entry(&keys, "AUTH_MODE"), Some("auth"));
    assert_eq!(entry(&keys, "qbt_sid"), Some("sid"));
    assert_eq!(entry(&keys, "SID"), Some("sid"));
    assert_eq!(entry(&keys, "app.kind"), None);
    assert_eq!(entry(&keys, "INSIDE"), None);
    assert_eq!(entry(&keys, "PHPSESSID"), Some("phpsessid"));
}

#[test]
fn settings_are_secret_s_settings() {
    let keys = Keys::settings();
    for name in [
        "USER",
        "SESSION_ID",
        "AUTH_MODE",
        "keyboard.layout",
        "token_count",
        "qbt_sid",
        "php.sid",
        "SID",
        "INSIDE",
        "SIDE_PANEL",
        "PHPSESSID",
        "DATA_ROOT",
        "TZ",
        "app.kind",
        "",
        "bearer",
        "X-Cookie-Name",
        "PRIVATE_KEY_PATH",
        "émile_token",
        "ésid",
        "TO_KEN",
        "P-ASS",
        "SE CRET",
        "S_ID",
        "MYAPP_PASS",
    ] {
        assert_eq!(
            entry(&keys, name).is_some(),
            lunarlight_secret::withheld::is_secret(name),
            "{name}"
        );
    }
}

#[test]
fn a_name_is_held_where_one_of_the_keys_is_it() {
    let keys = Keys::private_content().and(Keys::credentials());
    for name in ["filename", "DB_PASSWORD", "dbPass", "PWD"] {
        assert!(keys.holds(name), "{name}");
    }
    for name in ["", "compass", "max_tokens", "name"] {
        assert!(!keys.holds(name), "{name}");
    }
    assert!(!Keys::none().holds("password"));
    assert!(Keys::settings().holds("mail.password"));
}

#[test]
fn a_blank_entry_is_no_entry() {
    let keys = Keys::none()
        .holding(&["", "_"])
        .ending(&[" "])
        .named(&["-"]);
    assert_eq!(keys, Keys::none());
    assert_eq!(entry(&keys, "anything"), None);
}

/// Every text of digits and dots up to six long is a decimal exactly where
/// it reads as an `f64`, and so is one longer than any float holds.
#[test]
fn a_text_of_digits_and_dots_is_a_decimal_where_it_reads_as_a_float() {
    let mut texts = every_text(&["0", "7", "."], 6);
    texts.push("9".repeat(400));
    texts.push(format!("{}.{}", "9".repeat(400), "9".repeat(400)));
    for text in &texts {
        assert_eq!(is_decimal(text), text.parse::<f64>().is_ok(), "{text:?}");
    }
    assert!(texts.len() > 1000);
}

#[test]
fn an_amount_is_a_decimal_with_a_unit_or_none() {
    for amount in ["12", "0.5", "1.", ".5", "98%", "12ms", "3.5kHz"] {
        assert!(is_amount(amount), "{amount}");
    }
    for other in ["", ".", "ms", "1..2", "1.2.3", "12 ms", "12parsecs", "%"] {
        assert!(!is_amount(other), "{other}");
    }
}
