//! The marker that stands for what is withheld, the default one and a
//! project's own.

use super::*;

/// A wording a project already shows, which is several words: the shape a
/// marker of one word cannot test.
const WORDED: &str = "(set, not shown)";

fn worded() -> Withholder<'static> {
    Withholder::new(WORDED).unwrap()
}

#[test]
fn a_project_s_own_marker_stands_wherever_the_default_would() {
    let secret = a_credential();
    let rules = worded();
    assert_eq!(rules.marker(), WORDED);
    assert_eq!(Withholder::default().marker(), REDACTED);
    assert_eq!(
        rules.withheld(&format!("INDEXER_APIKEY={secret}")),
        "INDEXER_APIKEY= (set, not shown)"
    );
    assert_eq!(
        rules.withheld(&format!("worker refused: api_key: {secret} twice")),
        "worker refused: api_key: (set, not shown) twice"
    );
    assert_eq!(
        rules.withheld(&format!("Authorization: Bearer {secret}")),
        "Authorization: (set, not shown)"
    );
    assert_eq!(
        rules.without_query(&format!("https://indexer.example/api?apikey={secret}")),
        "https://indexer.example/api?(set, not shown)"
    );
    assert_eq!(
        rules.without_credentials(&format!(
            "https://ana:{secret}@indexer.example/Auth/Keys/{secret}?apikey={secret}#top"
        )),
        "https://(set, not shown)@indexer.example/Auth/Keys/(set, not shown)?(set, not shown)"
    );
    assert_eq!(
        rules.withheld_text(&format!("the key expired\nINDEXER_APIKEY={secret}\n")),
        "the key expired\nINDEXER_APIKEY= (set, not shown)"
    );
    assert_eq!(
        rules.withheld_by(&format!("OPENVPN_USER={secret}"), &|name| name
            == "DATA_ROOT"),
        "OPENVPN_USER= (set, not shown)"
    );
}

#[test]
fn a_marker_of_several_words_is_read_back_as_the_marker_and_not_as_a_value() {
    // Read as a value, the front of the marker is withheld and its tail is left
    // standing, so the line grows on every pass after the first.
    let rules = worded();
    for line in [
        "worker refused: api_key=(set, not shown)",
        "worker refused: api_key: (set, not shown)",
        "INDEXER_APIKEY=(set, not shown)",
        "INDEXER_APIKEY= (set, not shown)",
        "https://indexer.example/api?(set, not shown)",
        "Authorization: (set, not shown)",
    ] {
        assert_eq!(rules.withheld(line), line, "the marker was read as a value");
    }
}

#[test]
fn a_front_of_a_marker_is_a_value_and_is_withheld() {
    // A marker made of letters has fronts that are passwords.
    let hidden = Withholder::new("hidden").unwrap();
    for (line, shown) in [
        ("password: hid", "password: hidden"),
        ("password: hidden", "password: hidden"),
        ("password:", "password:"),
        ("refused: api_key=h", "refused: api_key=hidden"),
        (
            "refused: api_key: hid twice",
            "refused: api_key: hidden twice",
        ),
    ] {
        assert_eq!(hidden.withheld(line), shown);
    }
    assert_eq!(hidden.path_without_credentials("/keys/h"), "/keys/hidden");
    assert_eq!(withheld("password: [RED"), format!("password: {REDACTED}"));
}

#[test]
fn a_marker_of_several_words_is_one_word_wherever_it_stands() {
    let rules = worded();
    for line in [
        "refused: api_key: (set, not shown) twice",
        "refused: api_key=(set, not shown) twice",
        "refused: https://(set, not shown)@host.example/keys/(set, not shown) twice",
    ] {
        assert_eq!(rules.withheld(line), line);
    }
    assert_eq!(
        rules.words(" a  b(set, not shown)c\td "),
        ["a", "b(set, not shown)c", "d"]
    );
    assert_eq!(rules.words(" \t"), Vec::<&str>::new());
    // White space around a marker is no part of what is read back.
    let spaced = Withholder::new(" not shown ").unwrap();
    for line in ["password: not shown", "refused: api_key: not shown twice"] {
        assert_eq!(spaced.withheld(line), line);
    }
}

#[test]
fn a_marker_that_shows_nothing_is_refused() {
    assert_eq!(Withholder::new(""), None);
    assert_eq!(Withholder::new("  \t"), None);
    assert_eq!(Withholder::new(REDACTED), Some(Withholder::default()));
    assert_ne!(Withholder::new("x"), Some(Withholder::default()));
}

#[test]
fn the_default_marker_is_the_one_every_function_of_the_module_writes() {
    let secret = a_credential();
    assert_eq!(
        withheld(&format!("api_key={secret}")),
        "api_key= [REDACTED]"
    );
    assert_eq!(
        withheld(&format!("worker refused: api_key={secret}")),
        "worker refused: api_key=[REDACTED]"
    );
    assert_eq!(
        withheld_text(&format!("a: b c\ntoken={secret}")),
        "a: b c\ntoken= [REDACTED]"
    );
    assert_eq!(
        without_query(&format!("https://indexer.example/api?r={secret}")),
        "https://indexer.example/api?[REDACTED]"
    );
    assert_eq!(
        without_credentials(&format!("https://{secret}@indexer.example/")),
        "https://[REDACTED]@indexer.example/"
    );
    assert_eq!(
        withheld_by(&format!("PUID={secret}"), &|_| false),
        "PUID= [REDACTED]"
    );
}
