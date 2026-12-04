use super::*;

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
    for key in ["client", "secret_santa", "mail.password", "tokens", ""] {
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
    assert_eq!(entry(&keys, "mail.password"), Some("password"));
    assert_eq!(entry(&keys, "sync.relay_credentials"), Some("credential"));
    assert_eq!(entry(&keys, "APP_KEY"), Some("key"));
    assert_eq!(entry(&keys, "app.previous_keys"), Some("keys"));
    assert_eq!(entry(&keys, "app.kind"), None);
    assert_eq!(entry(&keys, "keyboard.layout"), None);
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
