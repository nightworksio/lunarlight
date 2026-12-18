use super::*;

#[test]
fn a_public_api_is_at_its_provider_s_base() {
    assert_eq!(Api::anthropic().base(), ANTHROPIC_API);
    assert_eq!(Api::openai().base(), OPENAI_API);
    assert_eq!(Api::gemini().base(), GEMINI_API);
    assert_eq!(Api::typesafe().base(), TYPESAFE_API);
    for (api, provider) in [
        (Api::anthropic(), Provider::Anthropic),
        (Api::openai(), Provider::OpenAi),
        (Api::gemini(), Provider::Gemini),
        (Api::typesafe(), Provider::TypeSafe),
    ] {
        assert_eq!(api.provider(), provider);
        assert!(!api.signed_by_caller());
        assert_eq!(api.format(), ChatFormat::JsonSchema);
    }
    let names: Vec<&str> = Provider::ALL
        .iter()
        .map(|provider| provider.name())
        .collect();
    assert_eq!(
        names,
        [
            "anthropic",
            "openai",
            "chat",
            "gemini",
            "bedrock",
            "typesafe",
            "workers-ai",
            "spin"
        ]
    );
    let bound: Vec<Provider> = Provider::ALL
        .into_iter()
        .filter(|provider| provider.bound())
        .collect();
    assert_eq!(bound, [Provider::WorkersAi, Provider::Spin]);
    let formatted: Vec<Provider> = Provider::ALL
        .into_iter()
        .filter(|provider| provider.takes_chat_format())
        .collect();
    assert_eq!(formatted, [Provider::Chat, Provider::WorkersAi]);
    let formats: Vec<&str> = ChatFormat::ALL.iter().map(|format| format.name()).collect();
    assert_eq!(
        formats,
        ["json_schema", "schema_alone", "json_object", "told"]
    );
    let held: Vec<bool> = ChatFormat::ALL
        .iter()
        .map(|format| format.holds())
        .collect();
    assert_eq!(held, [true, true, false, false]);
}

#[test]
fn a_provider_and_a_format_are_found_by_their_names_alone() {
    for provider in Provider::ALL {
        assert_eq!(Provider::named(provider.name()), Some(provider));
    }
    for format in ChatFormat::ALL {
        assert_eq!(ChatFormat::named(format.name()), Some(format));
    }
    for other in ["", "Chat", "openai ", "workers_ai", "workersai"] {
        assert_eq!(Provider::named(other), None, "{other:?}");
    }
    for other in ["", "JSON_SCHEMA", "json-schema", "json_schema ", "schema"] {
        assert_eq!(ChatFormat::named(other), None, "{other:?}");
    }
    assert_eq!(Provider::nearest("workers_ai"), Some(Provider::WorkersAi));
    assert_eq!(Provider::nearest("open-ai"), Some(Provider::OpenAi));
    assert_eq!(
        ChatFormat::nearest("json-schema"),
        Some(ChatFormat::JsonSchema)
    );
    assert_eq!(ChatFormat::nearest("Told"), Some(ChatFormat::Told));
    assert_eq!(ChatFormat::nearest("xml"), None);
}

#[test]
fn a_model_a_host_runs_has_no_base_and_takes_no_url_or_key() {
    for (api, provider) in [
        (Api::workers_ai(), Provider::WorkersAi),
        (Api::spin(), Provider::Spin),
    ] {
        assert_eq!(api.provider(), provider);
        assert_eq!(api.base(), "");
        assert!(!api.signed_by_caller());
        let refused = |result: Result<Api, Error>| result.unwrap_err().reason();
        assert_eq!(
            refused(api.clone().at("https://x.example")),
            Kind::Unsupported
        );
        assert_eq!(
            refused(api.clone().at_allowing_http("http://x.example")),
            Kind::Unsupported
        );
        assert_eq!(
            refused(api.clone().key(Secret::new("k".to_owned()))),
            Kind::Unsupported
        );
    }
    // Workers AI holds the answer as its JSON Mode page writes it, the
    // schema alone; a chat server in `OpenAI`'s shape.
    assert_eq!(Api::workers_ai().format(), ChatFormat::SchemaAlone);
    assert_eq!(
        Api::chat("https://x.example").unwrap().format(),
        ChatFormat::JsonSchema
    );
    assert_eq!(Api::spin().format(), ChatFormat::JsonSchema);
    assert_eq!(
        Api::workers_ai()
            .chat_format(ChatFormat::JsonSchema)
            .format(),
        ChatFormat::JsonSchema
    );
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
fn plain_http_to_any_host_is_asked_for_by_name() {
    let chat = Api::chat_allowing_http("http://gpu.lan:8000/v1/").unwrap();
    assert_eq!(chat.provider(), Provider::Chat);
    assert_eq!(chat.base(), "http://gpu.lan:8000/v1");
    assert_eq!(
        chat.at("http://other.lan/v1").unwrap().base(),
        "http://other.lan/v1"
    );
    let bedrock = Api::bedrock_allowing_http("http://bedrock.lan:4566").unwrap();
    assert_eq!(bedrock.provider(), Provider::Bedrock);
    assert_eq!(bedrock.base(), "http://bedrock.lan:4566");
    assert!(bedrock.signed_by_caller());
    assert_eq!(
        bedrock.at("http://other.lan").unwrap().base(),
        "http://other.lan"
    );
    for base in [
        "https://x.example",
        "https://bedrock-runtime.eu-west-1.amazonaws.com",
    ] {
        assert_eq!(Api::chat_allowing_http(base).unwrap().base(), base);
        assert_eq!(Api::bedrock_allowing_http(base).unwrap().base(), base);
    }
    for base in [
        "http://user:pw@x.example",
        "ftp://x.example",
        "http://x.example/?q=1",
    ] {
        let refused = |api: Result<Api, Error>| api.unwrap_err().reason();
        assert_eq!(
            refused(Api::chat_allowing_http(base)),
            Kind::BadUrl,
            "{base}"
        );
        assert_eq!(
            refused(Api::bedrock_allowing_http(base)),
            Kind::BadUrl,
            "{base}"
        );
    }
}

#[test]
fn bedrock_is_signed_by_its_caller_unless_it_has_a_key() {
    let bedrock = Api::bedrock("https://bedrock-runtime.eu-west-1.amazonaws.com").unwrap();
    assert!(bedrock.signed_by_caller());
    assert!(
        !bedrock
            .key(Secret::new("k".to_owned()))
            .unwrap()
            .signed_by_caller()
    );
    assert!(Api::bedrock("http://localhost:4566").is_err());
}

#[test]
fn another_base_keeps_what_else_was_set() {
    let api = Api::anthropic()
        .key(Secret::new("k".to_owned()))
        .unwrap()
        .limits(Limits::default().excerpt(7))
        .at("https://foundry.example/anthropic/v1")
        .unwrap();
    assert_eq!(api.base(), "https://foundry.example/anthropic/v1");
    assert_eq!(api.read_within().most_excerpt(), 7);
    assert!(api.secret().is_some());
    assert!(Api::anthropic().at("http://localhost:1").is_err());
}

#[test]
fn a_key_a_header_cannot_carry_as_it_is_is_refused_when_it_is_given() {
    for given in ["", "sk\n", "sk\r\nX-Other: 1", " sk", "sk ", "s\u{f6}k"] {
        let refused = Api::anthropic().key(Secret::new(given.to_owned()));
        assert_eq!(refused.unwrap_err().reason(), Kind::BadKey, "{given:?}");
    }
    assert!(Api::openai().key(Secret::new("a key".to_owned())).is_ok());
}

#[test]
fn a_key_is_never_shown() {
    let api = Api::openai()
        .key(Secret::new("sk-test-very-secret".to_owned()))
        .unwrap();
    let shown = format!("{api:?}");
    assert!(!shown.contains("very-secret"), "{shown}");
}

#[test]
fn limits_stay_within_their_bounds() {
    let limits = Limits::default();
    assert_eq!(limits, Limits::new());
    assert_eq!(
        (
            limits.most_answer(),
            limits.most_depth(),
            limits.most_excerpt()
        ),
        (MOST_ANSWER_BYTES, MOST_DEPTH, MOST_EXCERPT)
    );
    let set = limits.answer(0).depth(0).excerpt(0);
    assert_eq!(
        (set.most_answer(), set.most_depth(), set.most_excerpt()),
        (1, 1, 0)
    );
    assert_eq!(limits.depth(1_000).most_depth(), MOST_DEPTH_SET);
    assert_eq!(limits.most_steps(), crate::MOST_STEPS);
    assert_eq!(
        (limits.steps(0).most_steps(), limits.steps(9).most_steps()),
        (1, 9)
    );
}
