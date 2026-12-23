use super::*;

fn token() -> Secret<String> {
    Secret::named("DISCORD_TOKEN", "hunter2")
}

#[test]
fn a_text_exposes_its_secrets_only_when_asked() {
    let text = SecretText::plain("Bot ").and_secret(token()).and("!");
    assert_eq!(*text.expose(), "Bot hunter2!");
    assert_eq!(text.redacted(), "Bot [REDACTED:DISCORD_TOKEN]!");
    assert_eq!(text.to_string(), "Bot [REDACTED:DISCORD_TOKEN]!");
    assert!(!format!("{text:?}").contains("hunter2"));
    assert_eq!(
        text.segments(),
        [
            Segment::Plain("Bot ".to_owned()),
            Segment::Secret(token()),
            Segment::Plain("!".to_owned()),
        ]
    );
}

#[test]
fn a_text_is_a_secret_where_it_is_said_to_be_one() {
    let secret = SecretText::secret_if("hunter2", true);
    assert_eq!(
        secret,
        SecretText::secret(Secret::new("hunter2".to_owned()))
    );
    assert_eq!(*secret.expose(), "hunter2");
    assert!(secret.holds_secret());
    let plain = SecretText::secret_if("hunter2", false);
    assert_eq!(plain, SecretText::plain("hunter2"));
    assert!(!plain.holds_secret());
}

#[test]
fn a_secret_alone_is_a_text() {
    let text = SecretText::secret(token());
    assert_eq!(*text.expose(), "hunter2");
    assert_eq!(text.redacted(), "[REDACTED:DISCORD_TOKEN]");
    assert_eq!(*SecretText::default().expose(), "");
    assert_eq!(SecretText::default().redacted(), "");
    assert_eq!(SecretText::from(token()), text);
}

#[test]
fn a_text_writes_what_its_caller_asks_for_in_place_of_each_secret() {
    let text = SecretText::plain("Bot ")
        .and_secret(token())
        .and("!")
        .and_secret(Secret::new("x"));
    assert_eq!(
        text.redacted_with(|_| crate::REDACTED),
        "Bot [REDACTED]![REDACTED]"
    );
    assert_eq!(text.redacted_with(|_| ""), "Bot !");
    assert_eq!(text.redacted_with(Secret::redacted), text.redacted());
    let mut asked = Vec::new();
    let named = text.redacted_with(|secret| {
        asked.push(secret.clone());
        secret.name().unwrap_or("?").to_owned()
    });
    assert_eq!(named, "Bot DISCORD_TOKEN!?");
    assert_eq!(asked, [token(), Secret::new("x")]);
    assert_eq!(SecretText::default().redacted_with(|_| "x"), "");
}

#[test]
fn a_plain_text_is_shown_as_it_is() {
    for text in [
        SecretText::plain("https://example.org/a"),
        SecretText::from("https://example.org/a"),
        SecretText::from("https://example.org/a".to_owned()),
    ] {
        assert_eq!(*text.expose(), "https://example.org/a");
        assert_eq!(text.redacted(), "https://example.org/a");
    }
}

#[test]
fn the_exposed_text_is_built_in_a_buffer_of_its_whole_length() {
    let text = SecretText::plain("Bot ").and_secret(token()).and("!");
    let exposed = text.expose();
    assert_eq!(exposed.len(), 12);
    assert_eq!(exposed.capacity(), 12);
}

#[test]
fn texts_are_equal_by_their_pieces() {
    let text = SecretText::plain("Bot ").and_secret(token());
    assert_eq!(text, text.clone());
    assert_ne!(
        text,
        SecretText::plain("Bot ").and_secret(Secret::named("DISCORD_TOKEN", "hunter3"))
    );
    assert_ne!(text, SecretText::plain("Bot hunter2"));
}

#[test]
fn a_text_serialises_as_one_redacted_string() {
    let text = SecretText::plain("Bot ").and_secret(token());
    assert_eq!(
        serde_json::to_string(&text).unwrap(),
        "\"Bot [REDACTED:DISCORD_TOKEN]\""
    );
    assert_eq!(
        serde_json::to_string(text.expose().as_str()).unwrap(),
        "\"Bot hunter2\""
    );
}

#[test]
fn a_text_says_whether_it_holds_a_secret_and_which() {
    let empty = Secret::new("");
    assert!(!SecretText::default().holds_secret());
    assert!(!SecretText::plain("Bot ").and("!").holds_secret());
    assert!(SecretText::plain("Bot ").and_secret(token()).holds_secret());
    assert!(SecretText::secret(empty.clone()).holds_secret());
    let text = SecretText::secret(empty.clone())
        .and("/")
        .and_secret(token());
    assert_eq!(text.secrets().collect::<Vec<_>>(), [&empty, &token()]);
    assert_eq!(SecretText::plain("a").secrets().count(), 0);
}

#[test]
fn secrets_are_taken_out_of_a_text_the_longest_first() {
    let short = Secret::new("abc");
    let long = Secret::named("LONG", "abcdef");
    let said = "abcdef and abc";
    assert_eq!(
        without_secrets(said, [&short, &long], |_| crate::REDACTED),
        "[REDACTED] and [REDACTED]"
    );
    assert_eq!(
        without_secrets(said, [&short, &long], Secret::redacted),
        "[REDACTED:LONG] and [REDACTED]"
    );
    // Lengths are counted in bytes: `é` is two, so `é1` goes before `1x`
    // whichever is handed over first.
    let (accented, plain) = (Secret::new("é1"), Secret::new("1x"));
    assert_eq!(without_secrets("é1x", [&plain, &accented], |_| "#"), "#x");
    // Of two as long, the first handed over goes first.
    let (one, other) = (Secret::new("ab"), Secret::new("bc"));
    assert_eq!(without_secrets("abc", [&one, &other], |_| "#"), "#c");
    assert_eq!(without_secrets("abc", [&other, &one], |_| "#"), "a#");
}

#[test]
fn an_empty_secret_is_passed_over_and_a_text_without_any_is_kept() {
    let empty = Secret::new("");
    let mut asked = 0;
    let kept = without_secrets("abc", [&empty], |_| {
        asked += 1;
        "#"
    });
    assert_eq!((kept.as_str(), asked), ("abc", 0));
    assert_eq!(without_secrets("abc", [], |_| "#"), "abc");
    assert_eq!(without_secrets("", [&token()], |_| "#"), "");
    let text = SecretText::plain("u:").and_secret(token());
    assert_eq!(
        without_secrets("hunter2 hunter2", text.secrets(), |_| "#"),
        "# #"
    );
}

#[test]
fn a_text_carries_its_bound_secrets_by_name_and_hosts() {
    let bound = token().only_to(["api.example"]).unwrap();
    let text = SecretText::plain("key=")
        .and_secret(token())
        .and("&other=")
        .and_secret(bound.clone());
    let carried: Vec<Carried> = text.carried().collect();
    assert_eq!(carried, [bound.carried().unwrap()]);
    assert_eq!(
        carried.first().and_then(Carried::name),
        Some("DISCORD_TOKEN")
    );
    let none = SecretText::plain("key=").and_secret(token());
    assert_eq!(none.carried().count(), 0);
}

#[test]
fn a_whole_text_may_go_where_every_bound_secret_in_it_may() {
    let to = |hosts: &[&str]| token().only_to(hosts).unwrap();
    assert_eq!(SecretText::plain("a").and_secret(token()).bound(), None);
    assert_eq!(SecretText::default().bound(), None);
    let one = SecretText::secret(token()).and_secret(to(&["a.example", "b.example"]));
    assert_eq!(
        one.bound(),
        Some(Bound::new(["a.example", "b.example"]).unwrap())
    );
    let two = one.and_secret(to(&["b.example", "c.example"]));
    assert_eq!(two.bound(), Some(Bound::new(["b.example"]).unwrap()));
}
