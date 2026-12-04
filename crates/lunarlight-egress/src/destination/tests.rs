use super::*;

/// Assembled rather than written out, so no value that reads as a credential
/// sits in this source.
fn token() -> Secret<String> {
    Secret::named("HOOK", ["hunter", "2"].concat())
}

fn spelled(given: &SecretText) -> SecretText {
    Destination::of(given).unwrap().spelled(given.clone())
}

#[test]
fn a_url_whose_host_is_plainly_written_is_kept_with_its_secrets_where_they_were() {
    for opening in [
        "https://api.example/hook/",
        "HTTPS://API.example/hook/",
        "http://api.example:8080/",
        "https://[2000::7]/",
        "https://api.example/a b|\u{fc}/",
    ] {
        let given = SecretText::plain(opening).then_secret(token()).then("/x");
        assert_eq!(spelled(&given), given, "{opening}");
    }
}

#[test]
fn a_url_spelled_another_way_is_replaced_and_still_shows_no_secret() {
    let given = SecretText::plain("https://api.example:443/").then_secret(token());
    let spelled = spelled(&given);
    assert_eq!(spelled.redacted(), "[REDACTED]");
    assert_eq!(
        spelled.expose().as_str(),
        ["https://api.example/hunter", "2"].concat()
    );
}

/// A prefix of the authority is not the authority.
#[test]
fn a_url_that_only_begins_as_the_one_read_is_replaced() {
    for (given, read) in [
        ("https://api.example", "https://api.example/"),
        ("https://api.example?x=/", "https://api.example/?x=/"),
        ("https://api.example\\x", "https://api.example/x"),
        ("https://api.example:443/x", "https://api.example/x"),
        ("https:api.example/x", "https://api.example/x"),
    ] {
        assert_eq!(spelled(&given.into()), SecretText::plain(read), "{given}");
    }
}
