use super::{
    Withholder, is_secret, login, path_without_credentials, plain_name, withheld, withheld_by,
    withheld_text, without_credentials, without_query,
};
use crate::REDACTED;
use crate::testing::a_credential;

mod jwt;

#[test]
fn a_login_in_front_of_a_host_is_withheld_even_where_the_address_carries_no_query() {
    // The gap this closes: the query rule reached the password only as a
    // side-effect of there being a query to strip, so an address with none went
    // through whole: printed on the terminal, in `--json`, and from the API.
    // Pinned whole rather than asserted absent: what has to hold is that the host
    // survives, and "does not contain the password" is true of the empty string.
    let secret = a_credential();
    assert_eq!(
        withheld(&format!(
            "upstream https://ana:{secret}@indexer.example/api refused"
        )),
        format!("upstream https://{REDACTED}@indexer.example/api refused"),
    );
}

#[test]
fn a_port_after_a_host_is_not_a_password() {
    // The rule is a fact about URI syntax, not a guess: everything after the first
    // colon of a *userinfo* is a password, and an address with no userinfo has
    // none. Reading a port as one would delete the number an operator needs most.
    for line in [
        "the service at http://localhost:8989/api did not answer",
        "https://indexer.example:8443/ refused the connection",
    ] {
        assert_eq!(withheld(line), line, "a port was read as a password");
    }
}

#[test]
fn a_sentence_keeps_every_word_after_its_colon() {
    // What a check tells an operator is the service's own reason. Reading the
    // clause in front of the colon as the name of what follows replaced each of
    // these with a redaction: a diagnosis with the diagnosis taken out, on
    // every such error, every time.
    for line in [
        "Authentication failed: the server refused, try again later",
        "Grabbed Passengers: 2016.1080p.WEB-DL",
        "the indexer refused the key: your subscription has expired",
        "the indexer is rate-limiting this key (once a minute); try again shortly",
        "the download client recorded: Authentication failed, check the account",
        "The Passenger (2023) imported to /media/movies",
        "the disk is full: nothing was imported",
    ] {
        assert_eq!(withheld(line), line, "a sentence lost its words");
    }
}

#[test]
fn a_passphrase_under_a_credential_s_name_in_small_letters_is_withheld_whole() {
    // A value of several words is a value still where its name is a credential's
    // whole: a passphrase is written with spaces in it.
    for (line, kept) in [
        ("password: correct horse battery staple", "password:"),
        ("passphrase=correct horse battery", "passphrase="),
        ("secret: two words", "secret:"),
        ("tokens: two words", "tokens:"),
    ] {
        assert_eq!(withheld(line), format!("{kept} {REDACTED}"), "{line}");
    }
    // Capitalised, the name opens a sentence, and a name that is no
    // credential's whole is read by the words after it.
    for line in [
        "Password: the account is locked until tomorrow",
        "Secret: the vault answered nothing",
        "session: the cookie had expired",
        "passwordless: the link was sent",
    ] {
        assert_eq!(withheld(line), line, "a sentence lost its words");
    }
}

#[test]
fn the_reason_an_indexer_gives_for_refusing_a_key_reaches_the_operator() {
    // The live one. A check builds this from the indexer's own description, and
    // it is carried to a browser as a finding's detail, where the detail *is* the
    // message, so withholding it withholds the whole answer.
    let said = "your subscription has expired, renew at billing.example";
    let detail = format!("the indexer refused the key: {said}");
    assert!(withheld(&detail).contains(said), "{}", withheld(&detail));
}

#[test]
fn a_setting_line_still_loses_its_value_however_it_is_written() {
    let secret = a_credential();
    // Each case carries its name beside it rather than having one taken off the
    // line, because the line holds the credential and the name does not: and a
    // message argument is worked out only when the assertion fails, so anything
    // computed for one is a line no passing run ever reaches.
    for (name, line) in [
        ("INDEXER_APIKEY", format!("INDEXER_APIKEY={secret}")),
        ("USENET_PASS", format!("  USENET_PASS: {secret}")),
        (
            "WORKER_API_KEY",
            format!("      WORKER_API_KEY: {secret}:more"),
        ),
        (
            "WIREGUARD_PRIVATE_KEY",
            format!("WIREGUARD_PRIVATE_KEY={secret}=more"),
        ),
        (
            "PROVIDER_CREDENTIAL",
            format!("PROVIDER_CREDENTIAL={secret}"),
        ),
        // A name is a name whatever it is spelled with, so long as it is one word.
        (
            "homepage-var-jellyfin-key",
            format!("homepage-var-jellyfin-key={secret}"),
        ),
    ] {
        let shown = withheld(&line);
        assert!(
            shown.ends_with(REDACTED),
            "{name}: the value was not replaced by the marker"
        );
        assert!(
            !shown.contains(&secret),
            "{name}: the credential survived being withheld"
        );
    }
}

#[test]
fn a_field_written_into_a_sentence_still_loses_its_value() {
    // The shapes a service quotes its own configuration back in. Each names a
    // field, which is what separates them from a clause that ends on the same word.
    let secret = a_credential();
    // Each case says what the sentence around the credential must still read, so a
    // rule that took the credential by taking the line with it does not pass.
    for (line, survives) in [
        (
            format!("worker refused: api_key={secret}"),
            "worker refused",
        ),
        (
            format!("worker refused: api_key: {secret}"),
            "worker refused",
        ),
        (
            format!("worker refused: api_key:{secret}"),
            "worker refused",
        ),
        (
            format!("worker said: X-Api-Key: {secret} was rejected"),
            "was rejected",
        ),
        (format!("worker said: APIKEY: {secret}"), "worker said"),
        (
            format!("set PASSWORD={secret} in the environment file"),
            "in the environment file",
        ),
    ] {
        let shown = withheld(&line);
        assert!(
            !shown.contains(&secret),
            "{survives}: the credential survived being withheld"
        );
        assert!(
            shown.contains(REDACTED),
            "{survives}: nothing marked that a value had been taken"
        );
        assert!(
            shown.contains(survives),
            "{survives}: the sentence around the credential went with it"
        );
    }
}

#[test]
fn a_name_with_nothing_after_it_opens_a_block_and_keeps_its_shape() {
    assert_eq!(withheld("    AUTH_SETTINGS:"), "    AUTH_SETTINGS:");
    assert_eq!(withheld("services:"), "services:");
}

#[test]
fn a_line_with_no_separator_at_all_is_returned_as_it_came() {
    for line in ["", "  # a comment", "worker keeps restarting"] {
        assert_eq!(withheld(line), line);
    }
}

#[test]
fn an_ordinary_setting_keeps_its_value() {
    for line in [
        "    image: ghcr.io/example/worker:4.0",
        "      PUID: 1000",
        "DATA_ROOT=/srv/media",
    ] {
        assert_eq!(withheld(line), line);
    }
}

#[test]
fn a_marker_word_is_read_out_of_a_name_and_not_out_of_a_sentence() {
    for name in [
        "INDEXER_APIKEY",
        "USENET_PASS",
        "some_token",
        "NORDVPN_AUTH",
    ] {
        assert!(is_secret(name), "{name} holds a credential");
    }
    for name in ["DATA_ROOT", "TZ", "EXAMPLE_USENET"] {
        assert!(!is_secret(name), "{name} does not");
    }
}

#[test]
fn every_line_of_a_detail_is_read_on_its_own() {
    let secret = a_credential();
    let detail = format!("the indexer refused the key: it expired\nINDEXER_APIKEY={secret}");
    let shown = withheld_text(&detail);
    assert!(
        shown.contains("it expired"),
        "the reason on the first line went with the credential on the second"
    );
    assert!(
        !shown.contains(&secret),
        "the credential on the second line survived being withheld"
    );
}

#[test]
fn a_key_that_is_not_the_first_parameter_of_an_address_does_not_ride_out_in_it() {
    // The live shape. A client builds `?t=search&apikey=…` to query an indexer,
    // and the services around it quote the address they failed on into the lines
    // that become an error's detail. Read as a name, what stands in front of the
    // first equals sign of that address is `https://indexer.example/api?t`: no
    // marker in it, so it vouched for everything behind it, key included.
    let secret = a_credential();
    let line =
        format!("worker: GET https://indexer.example/api?t=search&q=foo&apikey={secret} failed");
    let shown = withheld(&line);

    assert!(
        !shown.contains(&secret),
        "the key behind the second parameter survived being withheld"
    );
    // And what the sentence was for survives: which service, which address, and
    // that the request failed.
    assert!(
        shown.contains("worker: GET"),
        "which service made the request went with the key"
    );
    assert!(
        shown.contains("https://indexer.example/api?"),
        "the address the request went to went with the key"
    );
    assert!(
        shown.ends_with("failed"),
        "that the request failed went with the key"
    );
}

#[test]
fn a_question_mark_with_no_parameters_after_it_is_somebody_asking_a_question() {
    // A query string is parameters; a question mark on its own is a log line.
    assert_eq!(
        withheld("worker said: is the indexer reachable? nothing answered"),
        "worker said: is the indexer reachable? nothing answered"
    );
}

#[test]
fn a_sentence_beginning_on_a_marker_word_keeps_the_rest_of_itself() {
    // Every service that refuses a credential answers 401, and the word most of
    // them write in front of the reason carries a marker. Read as the name of what
    // follows, that one word took the whole reason with it.
    for line in [
        "Unauthorized: the request was refused by the indexer",
        "Token: the session had already expired",
        "Password: the account is locked until tomorrow",
    ] {
        assert_eq!(withheld(line), line, "a sentence lost its words");
    }
}

#[test]
fn a_credential_under_a_word_of_a_name_is_still_withheld() {
    // The other side of the same rule, and why the sentence is judged on what
    // follows the name rather than on the name alone: a value is one word.
    let secret = a_credential();
    for (name, line) in [
        ("password", format!("password: {secret}")),
        ("api_key", format!("api_key: {secret}")),
        ("token", format!("token={secret}")),
    ] {
        let shown = withheld(&line);
        assert!(
            !shown.contains(&secret),
            "{name}: the credential survived being withheld"
        );
        assert!(
            shown.contains(REDACTED),
            "{name}: nothing marked that a value had been taken"
        );
    }
}

#[test]
fn text_that_has_already_been_withheld_comes_back_as_it_was() {
    // Laundered where a service's words are read and again where the report
    // carrying them is serialised. The marker is not a value: read as one it is
    // withheld in half, and the line grows a tail on every pass after the first.
    for line in [
        "worker refused: api_key=[REDACTED]",
        "worker refused: api_key: [REDACTED]",
        "INDEXER_APIKEY=[REDACTED]",
        "https://indexer.example/api?[REDACTED]",
        "http://127.0.0.1:8096/Auth/Keys/[REDACTED]",
    ] {
        assert_eq!(withheld(line), line, "the marker was read as a value");
    }
}

#[test]
fn a_name_a_list_does_not_vouch_for_loses_its_value_whatever_it_is_called() {
    // The other door. Where the text is a settings file there is a list to read
    // names against, and a name nobody has argued for is withheld: including one
    // no marker word names, which is the case a list exists for.
    let account = ["p", "1234567"].concat();
    let vouched = |name: &str| name == "DATA_ROOT";

    assert_eq!(
        withheld_by(&format!("OPENVPN_USER={account}"), &vouched),
        format!("OPENVPN_USER= {REDACTED}")
    );
    assert_eq!(
        withheld_by("DATA_ROOT=/srv/media", &vouched),
        "DATA_ROOT=/srv/media"
    );
}

#[test]
fn an_address_keeps_its_address_and_loses_its_query() {
    // Assembled rather than written out, and a placeholder rather than a plausible
    // key: what this fixture has to be is withheld, and a run of hex in source is a
    // secret scanner's finding for as long as the commit exists.
    let key = ["the", "indexer", "key"].join("-");
    assert_eq!(
        without_query("https://indexer.example/api"),
        "https://indexer.example/api"
    );
    let shown = without_query(&format!("https://indexer.example/api?apikey={key}"));
    assert!(
        shown.starts_with("https://indexer.example/api?"),
        "the address went with the query it carried"
    );
    assert!(
        !shown.contains(&key),
        "the key in the query survived into the shown address"
    );
}

#[test]
fn a_login_written_in_front_of_a_host_is_withheld_whole() {
    // A password after the account, and a token standing where the account goes: a
    // service reached as `https://<token>@host` authenticates by the name alone, so
    // the whole login goes and the host and the path stay.
    let secret = a_credential();
    for written in [
        format!("https://operator:{secret}@indexer.example/api"),
        format!("https://{secret}@indexer.example/api"),
    ] {
        assert_eq!(
            without_credentials(&written),
            format!("https://{REDACTED}@indexer.example/api")
        );
    }
}

#[test]
fn a_login_goes_whether_or_not_the_address_also_carries_a_query() {
    // Both halves on one value, and the sentence around it kept: this is the shape a
    // service logs when the address it was configured with was refused.
    let secret = a_credential();
    let shown = withheld(&format!(
        "prowlarr refused https://{secret}@indexer.example/api?t=caps&apikey={secret}"
    ));
    assert!(
        !shown.contains(&secret),
        "a credential carried in two places survived in one of them"
    );
    assert!(
        shown.starts_with("prowlarr refused https://"),
        "the sentence went with the login"
    );
    assert!(
        shown.contains("@indexer.example/api?"),
        "the host and the fact of a query went with what they carried"
    );
}

/// A key standing as a path segment of its own: thirty-two hexadecimal digits, the
/// shape a media server's key and a tracker's passkey both take.
fn a_key() -> String {
    ["0123456789", "abcdef", "0123456789", "abcdef"].concat()
}

#[test]
fn a_key_in_a_path_is_withheld_and_the_rest_of_the_path_is_not() {
    let key = a_key();
    assert_eq!(
        without_credentials(&format!("http://127.0.0.1:8096/Auth/Keys/{key}")),
        format!("http://127.0.0.1:8096/Auth/Keys/{REDACTED}")
    );
    assert_eq!(
        without_credentials(&format!("https://tracker.example/{key}/announce")),
        format!("https://tracker.example/{REDACTED}/announce")
    );
    assert_eq!(
        without_credentials(&format!("http://127.0.0.1:8096/Auth/Keys/{}", "short")),
        format!("http://127.0.0.1:8096/Auth/Keys/{REDACTED}"),
        "a segment after one naming a key is that key, however short"
    );
    // Short and named after nothing: the path an operator needs to read.
    for kept in [
        "http://localhost:8989/api/v3/series/12345",
        "https://indexer.example/api/v3/system/status",
        "http://127.0.0.1:8096/Users/AuthenticateByName",
        // After an account or a sign-in rather than a key: a route, not a credential.
        "http://127.0.0.1:8080/api/v2/auth/login",
        "http://127.0.0.1:8096/Users/Me",
    ] {
        assert_eq!(without_credentials(kept), kept, "{kept}");
    }
}

#[test]
fn a_tracker_message_quoting_its_announce_address_loses_the_passkey() {
    let key = a_key();
    let shown = withheld(&format!(
        "Tracker error: https://tracker.example/{key}/announce answered unregistered torrent"
    ));
    assert!(!shown.contains(&key), "the passkey survived: {shown}");
    assert!(shown.contains("answered unregistered torrent"), "{shown}");
}

#[test]
fn a_header_carrying_a_credential_loses_the_rest_of_its_line() {
    let secret = a_credential();
    for (line, kept) in [
        (format!("Authorization: Bearer {secret}"), "Authorization:"),
        (format!("authorization: Basic {secret}"), "authorization:"),
        (
            format!("Proxy-Authorization: Basic {secret}"),
            "Proxy-Authorization:",
        ),
        (format!("Cookie: SID={secret}; theme=dark"), "Cookie:"),
        (
            format!("Set-Cookie: session={secret}; Path=/"),
            "Set-Cookie:",
        ),
        (
            format!("the request sent Authorization: Bearer {secret} and was refused"),
            "the request sent Authorization:",
        ),
    ] {
        // Named by what is kept rather than by the line, which holds the credential.
        let shown = withheld(&line);
        assert!(!shown.contains(&secret), "{kept} kept its credential");
        assert!(shown == format!("{kept} {REDACTED}"), "{kept}");
        assert!(withheld(&shown) == shown, "a second pass changed {kept}");
    }
}

#[test]
fn a_session_cookie_written_as_a_pair_loses_its_value() {
    let secret = a_credential();
    for (name, line) in [
        ("SID", format!("qBittorrent answered SID={secret}")),
        ("session", format!("signed in with session={secret}")),
    ] {
        assert!(!withheld(&line).contains(&secret), "{name}");
    }
    assert!(is_secret("SID") && is_secret("qbt_sid") && is_secret("SESSION_TOKEN"));
    assert!(!is_secret("INSIDE") && !is_secret("RESIDENT"));
}

#[test]
fn an_address_that_carries_no_password_is_shown_exactly_as_it_was_written() {
    // The cost of firing wrongly is the whole reason this is narrow: a rule that took
    // a path apart because it held a colon would hide the value somebody came to read.
    for kept in [
        "https://indexer.example/api",
        // Colons and an at-sign, none of them in an authority.
        "https://indexer.example/api/v3:search/user@host",
        "/srv/media/tv",
        "Europe/Amsterdam",
        "127.0.0.1:8989",
        "",
    ] {
        assert_eq!(without_credentials(kept), kept, "{kept}");
    }
}

/// An account name for the VPN is a credential: for many providers it is a token.
#[test]
fn a_vpn_account_name_reads_as_a_credential() {
    assert!(is_secret("OPENVPN_USER"));
    assert!(is_secret("USENET_USER"));
}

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

#[test]
fn a_login_is_found_in_the_authority_and_nowhere_else() {
    assert_eq!(
        login("https://ana:pw@indexer.example/api"),
        Some(("https", "ana:pw", "@indexer.example/api"))
    );
    // The last `@` of the authority is the one every client splits on.
    assert_eq!(
        login("https://a@b@indexer.example"),
        Some(("https", "a@b", "@indexer.example"))
    );
    assert_eq!(
        login("https://tok@indexer.example?x=1"),
        Some(("https", "tok", "@indexer.example?x=1"))
    );
    assert_eq!(
        login("https://tok@indexer.example#top"),
        Some(("https", "tok", "@indexer.example#top"))
    );
    for none in [
        "https://indexer.example/user@host",
        "https://indexer.example?mail=user@host",
        "https://indexer.example#user@host",
        "https://indexer.example",
        "user@host",
        "",
    ] {
        assert_eq!(login(none), None, "{none}");
    }
}

#[test]
fn no_rule_shows_a_credential_another_rule_is_there_to_withhold() {
    // Each rule withholds one place in a word and shows the rest of it as it was
    // written, and the rest is where another rule's credential stands. Each line is
    // pinned whole, and read a second time, so a rule that took a credential by
    // taking more than it should, or left something for a second pass, does not pass.
    let secret = a_credential();
    let key = a_key();
    for (line, shown) in [
        // A login in front of an address whose query names a key: the setting rule
        // read everything in front of `=` as the name, password and all.
        (
            format!("said: https://ana:{secret}@api.example/v1?apikey={secret} and more"),
            "said: https://[REDACTED]@api.example/v1?[REDACTED] and more".to_owned(),
        ),
        // The marker word stands in the login, the host or the path rather than in
        // the parameter, and still makes a name of everything up to the `=`.
        (
            format!("said: https://user:{secret}@api.example/v1?q=1 and more"),
            "said: https://[REDACTED]@api.example/v1?[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: https://ana:{secret}@auth.example/v1?q=1 and more"),
            "said: https://[REDACTED]@auth.example/v1?[REDACTED] and more".to_owned(),
        ),
        // A login of a name alone, which can be the token itself.
        (
            format!("said: https://ana@api.example/v1?apikey={secret} and more"),
            "said: https://[REDACTED]@api.example/v1?[REDACTED] and more".to_owned(),
        ),
        // A password with an equals sign in it: the front of it was a name.
        (
            format!("said: https://user:{secret}={secret}@api.example/ and more"),
            "said: https://[REDACTED]@api.example/ and more".to_owned(),
        ),
        // A login written with its `@` and `:` percent-encoded.
        (
            format!("said: https://ana%40mail.example%3A{secret}@api.example/v1?apikey=x and more"),
            "said: https://[REDACTED]@api.example/v1?[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: https://ana%3A{secret}@api.example/ and more"),
            "said: https://[REDACTED]@api.example/ and more".to_owned(),
        ),
        // A setting whose value is an address with a login.
        (
            format!("url=https://ana:{secret}@api.example/v1"),
            "url=https://[REDACTED]@api.example/v1".to_owned(),
        ),
        (
            format!("said: url=https://ana:{secret}@api.example/v1?apikey={secret} and more"),
            "said: url=https://[REDACTED]@api.example/v1?[REDACTED] and more".to_owned(),
        ),
        // The same joined by a colon: read at the equals sign in its query, the name
        // was the address, password and all.
        (
            format!("said: api_key:https://ana:{secret}@api.example/x?k=v and more"),
            "said: api_key:[REDACTED] and more".to_owned(),
        ),
        // Several addresses in one word, and several on one line.
        (
            format!("PEERS=https://ana:{secret}@one.example,https://bob:{secret}@two.example"),
            "PEERS=https://[REDACTED]@one.example,https://[REDACTED]@two.example".to_owned(),
        ),
        (
            format!("said: https://one.example/,https://bob:{secret}@two.example/ and more"),
            "said: https://one.example/,https://[REDACTED]@two.example/ and more".to_owned(),
        ),
        (
            format!(
                "from https://ana:{secret}@one.example/v1?apikey={secret} to https://bob:{secret}@two.example/ failed"
            ),
            "from https://[REDACTED]@one.example/v1?[REDACTED] to https://[REDACTED]@two.example/ failed"
                .to_owned(),
        ),
        // A key in the path in front of the query, and a key in the path with an equals
        // sign in it.
        (
            format!("said: https://api.example/Auth/Keys/{secret}?apikey=x and more"),
            "said: https://api.example/Auth/Keys/[REDACTED]?[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: https://tracker.example/{key}/announce?passkey=x and more"),
            "said: https://tracker.example/[REDACTED]/announce?[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: https://api.example/Auth/Keys/{secret}=x and more"),
            "said: https://api.example/Auth/Keys/[REDACTED] and more".to_owned(),
        ),
        // The whole line an address, which the line's first colon does not name.
        (
            format!("https://ana:{secret}@api.example/v1?apikey={secret}"),
            "https://[REDACTED]@api.example/v1?[REDACTED]".to_owned(),
        ),
        // A key ending on the `=` of base64, joined by a colon: read at its equals
        // sign, the name was the key.
        (
            format!("said: api_key:{secret}= and more"),
            "said: api_key:[REDACTED] and more".to_owned(),
        ),
        // A value with a colon in it, joined by an equals sign.
        (
            format!("said: token={secret}:{secret} and more"),
            "said: token=[REDACTED] and more".to_owned(),
        ),
        // An equals sign in the path names the key after it, and the colon of the
        // scheme names nothing.
        (
            format!("said: https://api.example/token={secret}/x and more"),
            "said: https://api.example/token=[REDACTED] and more".to_owned(),
        ),
    ] {
        pinned(&line, &shown);
    }
}

/// Holds `line` to being shown as `shown`, and `shown` to being shown as it is: a
/// rule that took a credential by taking more than it should, or left something for a
/// second pass, does not pass. Named by what is shown rather than by the line, which
/// holds the credential.
fn pinned(line: &str, shown: &str) {
    let once = withheld(line);
    assert!(once == shown, "{shown}");
    assert!(withheld(&once) == once, "a second pass changed {shown}");
}

#[test]
fn a_credential_behind_one_the_first_rule_does_not_reach_is_withheld() {
    // Where the first name, the first parameter or the URI syntax would stop a rule
    // short of the credential.
    let secret = a_credential();
    for (line, shown) in [
        // A token handed back to a page in the fragment, behind a parameter that is
        // not secret.
        (
            format!("said: https://app.example/cb#state=1&access_token={secret} and more"),
            "said: https://app.example/cb#[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: https://app.example/cb#access_token={secret} and more"),
            "said: https://app.example/cb#[REDACTED] and more".to_owned(),
        ),
        // Pairs with no question mark, the secret one not first.
        (
            format!("said: a=1&token={secret} and more"),
            "said: a=1&token=[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: a=1&token={secret}&b=2&api_key:{secret} and more"),
            "said: a=1&token=[REDACTED]&b=2&api_key:[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: theme=dark;session={secret} and more"),
            "said: theme=dark;session=[REDACTED] and more".to_owned(),
        ),
        // A password with a `/`, `?` or `#` written into it unencoded.
        (
            format!("said: https://ana:p/{secret}@api.example/v1 and more"),
            "said: https://[REDACTED]@api.example/v1 and more".to_owned(),
        ),
        (
            format!("said: https://ana:p?{secret}@api.example/v1?apikey=x and more"),
            "said: https://[REDACTED]@api.example/v1?[REDACTED] and more".to_owned(),
        ),
        (
            format!("said: https://ana:p#{secret}@api.example/ and more"),
            "said: https://[REDACTED]@api.example/ and more".to_owned(),
        ),
        (
            format!("said: https://ana:p/{secret}@x@api.example/v1 and more"),
            "said: https://[REDACTED]@api.example/v1 and more".to_owned(),
        ),
    ] {
        pinned(&line, &shown);
    }
}

#[test]
fn every_address_in_a_value_loses_its_login() {
    let secret = a_credential();
    assert_eq!(
        without_credentials(&format!(
            "https://ana:{secret}@one.example,https://bob:{secret}@two.example/x"
        )),
        "https://[REDACTED]@one.example,https://[REDACTED]@two.example/x"
    );
    assert_eq!(
        without_credentials(&format!(
            "https://proxy.example/via/https://bob:{secret}@two.example/x"
        )),
        "https://proxy.example/via/https://[REDACTED]@two.example/x"
    );
    assert_eq!(
        without_credentials("https://one.example/,https://two.example/x"),
        "https://one.example/,https://two.example/x"
    );
}

#[test]
fn a_shape_that_only_resembles_one_of_those_is_shown_as_it_was_written() {
    for line in [
        // A fragment that is a place on a page, and a `#` that is not in an address.
        "said: https://app.example/docs#top and more",
        "said: https://app.example/#/settings/profile and more",
        "said: issue #3=closed and more",
        // Pairs no name of which is secret, and an ampersand in prose.
        "said: a=1&b=2;c=3 and more",
        "said: salt&pepper; nothing else",
        // An `@` in a path, after a host, a host and its port, or an IPv6 address.
        "said: https://social.example/@ana and more",
        "said: http://localhost:3000/@vite/client and more",
        "said: http://[::1]:5173/@vite/client and more",
        // A colon in the authority and an `@` only in a later word or address.
        "said: https://h:x/a and b@c",
        "said: https://h:x/a,https://two.example/ and more",
        // The limit of the rule for a password cut short: a password of digits
        // before its slash reads as a port, as `localhost:3000` above must.
        "said: https://ana:12/34@api.example/ and more",
    ] {
        assert_eq!(withheld(line), line, "{line}");
    }
}

#[test]
fn a_login_cut_short_by_a_character_it_should_have_encoded_is_found_whole() {
    assert_eq!(
        login("https://ana:p/ss@indexer.example/api"),
        Some(("https", "ana:p/ss", "@indexer.example/api"))
    );
    assert_eq!(
        login("https://ana:p/s@s@indexer.example/api"),
        Some(("https", "ana:p/s@s", "@indexer.example/api"))
    );
    assert_eq!(
        login("https://ana:p/ss@h more@x"),
        Some(("https", "ana:p/ss", "@h more@x")),
        "the host ends with its word"
    );
    for none in [
        "https://ana:p/x more@h",
        "https://ana:p/x,https://bob@h",
        "http://localhost:3000/@vite",
        "http://[::1]:5173/@vite",
        "https://ana:/x@h",
        "https://ana:p/x",
    ] {
        assert_eq!(login(none), None, "{none}");
    }
    let secret = a_credential();
    assert_eq!(
        without_credentials(&format!(
            "https://app.example/cb#state=1&access_token={secret}"
        )),
        "https://app.example/cb#[REDACTED]"
    );
    assert_eq!(
        without_credentials("https://app.example/docs#top"),
        "https://app.example/docs#top"
    );
}

#[test]
fn a_name_is_compared_in_lower_case_without_what_parts_its_words() {
    assert_eq!(plain_name("To_KEN-of a\tB"), "tokenofa\tb");
    assert_eq!(plain_name("_- "), "");
    assert!(is_secret("TO_KEN") && is_secret("api key"));
}

#[test]
fn a_word_and_the_ends_of_a_text_are_told_by_unicode_s_white_space() {
    // A next line, a no-break space, an ideographic space and a tab part
    // words; a zero width space and U+FEFF are no white space.
    let words: Vec<&str> = super::names::words("\u{85}a\u{a0}\u{3000}b c\t").collect();
    assert_eq!(words, ["a", "b", "c"]);
    assert_eq!(super::names::words(" \u{2028}").count(), 0);
    assert_eq!(super::names::words("a\u{200b}b").count(), 1);
    assert_eq!(super::names::trimmed("\u{2003} a b\u{a0}\n"), "a b");
    assert_eq!(
        super::names::trimmed("\u{200b}a\u{feff}"),
        "\u{200b}a\u{feff}"
    );
    assert_eq!(super::names::trimmed(" \t"), "");
}

#[test]
fn a_path_alone_is_shown_as_it_is_in_its_address() {
    let secret = a_credential();
    for path in [
        String::new(),
        "/".to_owned(),
        "/api/v1/status".to_owned(),
        format!("/auth/tokens/{secret}"),
        "/0123456789abcdef0123456789abcdef/announce".to_owned(),
        format!("/api?key={secret}"),
        format!("/tokens/{secret}?key={secret}#top"),
        format!("/cb#access_token={secret}"),
        "/docs#top".to_owned(),
        format!("/via/https://ana:{secret}@host.example/x"),
    ] {
        let shown = path_without_credentials(&path);
        assert!(!shown.contains(&secret), "{shown}");
        assert_eq!(
            without_credentials(&format!("https://api.example{path}")),
            format!("https://api.example{shown}"),
        );
    }
    let rules = Withholder::new("(set, not shown)").unwrap();
    assert_eq!(
        rules.path_without_credentials(&format!("/tokens/{secret}?a")),
        "/tokens/(set, not shown)?(set, not shown)"
    );
}

#[test]
fn a_slash_in_a_query_or_a_fragment_opens_no_path() {
    // In a path, what follows the name goes.
    for kept in [
        "https://api.example#/tokens/given",
        "https://api.example#/settings",
    ] {
        assert_eq!(without_credentials(kept), kept);
    }
    assert_eq!(
        without_credentials("https://api.example#/0123456789abcdef0123456789abcdef"),
        "https://api.example#[REDACTED]"
    );
}

#[test]
fn a_strict_reading_withholds_what_only_may_be_a_credential() {
    let plain = Withholder::default();
    let strict = plain.strict();
    for (path, shown) in [
        ("/rsskey/x", "/rsskey/[REDACTED]"),
        ("/tokenauth/x/y", "/tokenauth/[REDACTED]/y"),
        ("/KeyBoard/x", "/KeyBoard/[REDACTED]"),
        ("/to_ken-s/x", "/to_ken-s/[REDACTED]"),
        ("/rsskey/token/x", "/rsskey/token/[REDACTED]"),
        (
            "/commit/0123456789abcdef0123456789abcdef01234567",
            "/commit/[REDACTED]",
        ),
        ("/a/my-annualreportof2024final-x", "/a/[REDACTED]"),
        ("/a/annualreportof2024fi", "/a/[REDACTED]"),
        ("/a/annualreportof2024f", "/a/annualreportof2024f"),
    ] {
        assert_eq!(strict.path_without_credentials(path), shown, "{path}");
    }
    for (line, shown) in [
        ("at 4f3c2b1a4f3c2b1a4f3c done", "at [REDACTED] done"),
        ("at (x_4f3c2b1a4f3c2b1a4f3c)", "at (x_[REDACTED])"),
        (
            "at 01234567890123456789 done",
            "at 01234567890123456789 done",
        ),
        ("at abcdefghijklmnopqrstuvwx", "at abcdefghijklmnopqrstuvwx"),
        ("release: build4f3c2b1a4f3c2b1a4f3c", "release: [REDACTED]"),
        (
            "https://d4f3c2b1a4f3c2b1a4f3c.example/a",
            "https://[REDACTED].example/a",
        ),
    ] {
        assert_eq!(strict.withheld(line), shown, "{line}");
        assert_eq!(strict.withheld(shown), shown, "{line}");
        assert_eq!(plain.withheld(line), line);
    }
    assert_eq!(
        strict.without_credentials("https://a.example/b#/c/annualreportof2024fin"),
        "https://a.example/b#[REDACTED]"
    );
}

#[test]
fn a_strict_reading_leaves_its_marker() {
    let marker = "withheld0123456789withheld";
    let strict = Withholder::new(marker).unwrap().strict();
    let line = "at 4f3c2b1a4f3c2b1a4f3c done";
    let shown = format!("at {marker} done");
    assert_eq!(strict.withheld(line), shown);
    assert_eq!(strict.withheld(&shown), shown);
    assert_eq!(strict.marker(), marker);
}

/// Every segment that the rules withhold, a strict reading withholds too, whatever
/// stands in front of it.
#[test]
fn what_the_rules_withhold_a_strict_reading_withholds_too() {
    let parts = [
        "monkey",
        "deploy-token",
        "token",
        "x",
        "commit",
        "",
        "auth",
        "0123456789abcdef0123456789abcdef01234567",
        "a@0123456789abcdef0123456789abcdef01234567",
        "4f3c2b1a4f3c2b1a4f3c",
    ];
    let plain = Withholder::default();
    let strict = plain.strict();
    for at in 0..parts.len().pow(4) {
        let part = |place: u32| parts[at / parts.len().pow(place) % parts.len()];
        let path = format!("/{}/{}/{}/{}", part(0), part(1), part(2), part(3));
        let shown = plain.path_without_credentials(&path);
        let more = strict.path_without_credentials(&path);
        assert_eq!(shown.split('/').count(), more.split('/').count(), "{path}");
        for (shown, more) in shown.split('/').zip(more.split('/')) {
            assert!(shown == more || more == REDACTED, "{path}: {shown}, {more}");
        }
    }
    for (path, shown) in [
        ("/monkey/deploy-token/x", "/monkey/[REDACTED]/[REDACTED]"),
        (
            "/monkey%2Fdeploy-token%2Fx",
            "/monkey%2F[REDACTED]%2F[REDACTED]",
        ),
    ] {
        assert_eq!(strict.path_without_credentials(path), shown);
    }
}
