use super::*;

fn token() -> Secret<String> {
    Secret::named("DISCORD_TOKEN", "hunter2")
}

#[test]
fn a_text_exposes_its_secrets_only_when_asked() {
    let text = SecretText::plain("Bot ").then_secret(token()).then("!");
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
        .then_secret(token())
        .then("!")
        .then_secret(Secret::new("x"));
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
    let text = SecretText::plain("Bot ").then_secret(token()).then("!");
    let exposed = text.expose();
    assert_eq!(exposed.len(), 12);
    assert_eq!(exposed.capacity(), 12);
}

#[test]
fn texts_are_equal_by_their_pieces() {
    let text = SecretText::plain("Bot ").then_secret(token());
    assert_eq!(text, text.clone());
    assert_ne!(
        text,
        SecretText::plain("Bot ").then_secret(Secret::named("DISCORD_TOKEN", "hunter3"))
    );
    assert_ne!(text, SecretText::plain("Bot hunter2"));
}

#[test]
fn a_text_serialises_as_one_redacted_string() {
    let text = SecretText::plain("Bot ").then_secret(token());
    assert_eq!(
        serde_json::to_string(&text).unwrap(),
        "\"Bot [REDACTED:DISCORD_TOKEN]\""
    );
    assert_eq!(
        serde_json::to_string(text.expose().as_str()).unwrap(),
        "\"Bot hunter2\""
    );
}
