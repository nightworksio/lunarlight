use super::*;

#[test]
fn a_public_api_is_at_its_provider_s_base() {
    assert_eq!(Api::anthropic().base(), ANTHROPIC_API);
    assert_eq!(Api::openai().base(), OPENAI_API);
    assert_eq!(Api::gemini().base(), GEMINI_API);
    for (api, provider) in [
        (Api::anthropic(), Provider::Anthropic),
        (Api::openai(), Provider::OpenAi),
        (Api::gemini(), Provider::Gemini),
    ] {
        assert_eq!(api.provider(), provider);
        assert!(!api.signed_by_caller());
    }
    let names: Vec<&str> = Provider::ALL
        .iter()
        .map(|provider| provider.name())
        .collect();
    assert_eq!(names, ["anthropic", "openai", "chat", "gemini", "bedrock"]);
    let formats: Vec<&str> = ChatFormat::ALL.iter().map(|format| format.name()).collect();
    assert_eq!(formats, ["json_schema", "json_object", "told"]);
}

#[test]
fn a_chat_server_may_be_plain_http_on_this_machine_alone() {
    assert_eq!(
        Api::chat("http://127.0.0.1:11434/v1/").unwrap().base(),
        "http://127.0.0.1:11434/v1"
    );
    assert_eq!(
        Api::chat("http://gpu.lan:8000/v1").unwrap_err().reason(),
        Kind::BadUrl
    );
    let lan = Api::chat("https://x.example")
        .unwrap()
        .at_allowing_http("http://gpu.lan:8000/v1")
        .unwrap();
    assert_eq!(lan.base(), "http://gpu.lan:8000/v1");
    assert!(lan.clone().at("http://other.lan/v1").is_ok());
    assert_eq!(
        Api::chat("https://user:pw@x.example").unwrap_err().reason(),
        Kind::BadUrl
    );
    assert!(Api::chat("https://x.example/v1?q=1").is_err());
}

#[test]
fn bedrock_is_signed_by_its_caller_unless_it_has_a_key() {
    let bedrock = Api::bedrock("https://bedrock-runtime.eu-west-1.amazonaws.com").unwrap();
    assert!(bedrock.signed_by_caller());
    assert!(!bedrock.key(Secret::new("k".to_owned())).signed_by_caller());
    assert!(Api::bedrock("http://localhost:4566").is_err());
}

#[test]
fn another_base_keeps_what_else_was_set() {
    let api = Api::anthropic()
        .key(Secret::new("k".to_owned()))
        .limits(Limits::default().excerpt(7))
        .at("https://foundry.example/anthropic/v1")
        .unwrap();
    assert_eq!(api.base(), "https://foundry.example/anthropic/v1");
    assert_eq!(api.read_within().excerpt_characters(), 7);
    assert!(api.secret().is_some());
    assert!(Api::anthropic().at("http://localhost:1").is_err());
}

#[test]
fn a_key_is_never_shown() {
    let api = Api::openai().key(Secret::new("sk-test-very-secret".to_owned()));
    let shown = format!("{api:?}");
    assert!(!shown.contains("very-secret"), "{shown}");
}

#[test]
fn limits_stay_within_their_bounds() {
    let limits = Limits::default();
    assert_eq!(
        (
            limits.answer_bytes(),
            limits.depth_read(),
            limits.excerpt_characters()
        ),
        (MOST_ANSWER_BYTES, MOST_DEPTH, MOST_EXCERPT)
    );
    let set = limits.answer(0).depth(0).excerpt(0);
    assert_eq!(
        (
            set.answer_bytes(),
            set.depth_read(),
            set.excerpt_characters()
        ),
        (1, 1, 0)
    );
    assert_eq!(limits.depth(1_000).depth_read(), MOST_DEPTH_SET);
    assert_eq!(limits.check_steps(), crate::MOST_STEPS);
    assert_eq!(
        (limits.steps(0).check_steps(), limits.steps(9).check_steps()),
        (1, 9)
    );
}
