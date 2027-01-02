use lunarlight_secret::Secret;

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
        let given = SecretText::plain(opening).and_secret(token()).and("/x");
        assert_eq!(spelled(&given), given, "{opening}");
    }
}

#[test]
fn a_url_spelled_another_way_is_replaced_and_still_shows_no_secret() {
    let given = SecretText::plain("https://api.example:443/").and_secret(token());
    let spelled = spelled(&given);
    assert_eq!(spelled.redacted(), "[REDACTED:HOOK]");
    assert_eq!(
        spelled.expose().as_str(),
        ["https://api.example/hunter", "2"].concat()
    );
}

#[test]
fn a_url_spelled_again_is_held_to_the_hosts_its_secrets_were_bound_to() {
    let bound = token().only_to(["api.example"]).unwrap();
    let given = SecretText::plain("https://api.example:443/").and_secret(bound.clone());
    let again = spelled(&given);
    assert_eq!(again.redacted(), "[REDACTED:HOOK]");
    assert_eq!(again.secrets().count(), 1);
    assert_eq!(again.bound().as_ref(), bound.bound());
    let names = |text: &SecretText| -> Vec<Option<String>> {
        let held = text.secrets();
        held.map(|held| held.name().map(str::to_owned)).collect()
    };
    assert_eq!(names(&again), [Some("HOOK".to_owned())]);
    // Two secrets bound apart leave a URL that may go where both may, and
    // that is named after neither.
    let other: Secret<String> = Secret::named("OTHER", "x");
    let other = other.only_to(["api.example", "cdn.example"]).unwrap();
    let two = given.clone().and("/").and_secret(other);
    assert_eq!(spelled(&two).bound().as_ref(), bound.bound());
    assert_eq!(names(&spelled(&two)), [None]);
    // A secret bound to nothing beside the bound one leaves its name out
    // of it.
    let beside: Secret<String> = Secret::named("BESIDE", "y");
    let mixed = given.and("/").and_secret(beside);
    assert_eq!(names(&spelled(&mixed)), [Some("HOOK".to_owned())]);
    // One with no bound secret in it is bound to nothing.
    let free = SecretText::plain("https://api.example:443/").and_secret(token());
    assert_eq!(spelled(&free).bound(), None);
    assert_eq!(names(&spelled(&free)), [Some("HOOK".to_owned())]);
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

/// The origin is written once, as every origin is compared.
#[test]
fn a_destination_s_origin_is_the_one_every_origin_is_compared_by() {
    let here = Destination::of(&SecretText::plain("HTTPS://API.example:443/x")).unwrap();
    assert_eq!(here.origin(), "https://api.example");
    let same = Url::parse("https://api.example/y").unwrap();
    let other = Url::parse("http://api.example/").unwrap();
    let elsewhere = Url::parse("ftp://api.example/").unwrap();
    assert!(here.same_origin(&same));
    assert!(!here.same_origin(&other));
    assert!(!here.same_origin(&elsewhere));
    for refused in ["ftp://api.example/", "mailto:ana@api.example", "not a url"] {
        assert!(
            matches!(
                Destination::of(&SecretText::plain(refused)),
                Err(InwardError::Nameless)
            ),
            "{refused}"
        );
    }
}

/// No DNS name has an empty label, and a URL parser reads a host with one,
/// so it is refused before anything reads the name. The root's one dot is
/// no empty label, and an address is no name.
#[test]
fn a_host_with_an_empty_label_names_no_host() {
    for refused in [
        "http://localhost../",
        "http://localhost.%2e/",
        "http://localhost\u{3002}\u{3002}/",
        "http://localhost\u{ff0e}\u{ff0e}/",
        "http://a.localhost../",
        "http://.api.example/",
        "http://api..example/",
        "http://./",
        "http://../",
    ] {
        assert!(
            matches!(
                Destination::of(&SecretText::plain(refused)),
                Err(InwardError::Nameless)
            ),
            "{refused}"
        );
    }
    for read in [
        ("http://api.example./", "api.example."),
        ("http://api.example/", "api.example"),
        ("http://127.0.0.1./", "127.0.0.1"),
        ("http://[::1]/", "[::1]"),
    ] {
        let destination = Destination::of(&SecretText::plain(read.0)).unwrap();
        assert_eq!(destination.host(), read.1, "{}", read.0);
    }
}
