use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_testkit::mutate::Mutator;
use lunarlight_testkit::{ScriptedHttp, answered};
use serde_json::{Value, json};

use super::*;
use crate::ask::{Image, ImageType, Message, Role};
use crate::testing::schema;
use lunarlight_http::run;

fn ask() -> Ask {
    Ask::new("model-1", schema(), 64)
        .system("Say how urgent it is.")
        .message(Message::user("The site is down."))
}

fn key() -> Secret<String> {
    Secret::new("test-key-not-shown".to_owned())
}

fn headers(request: &Request) -> Vec<String> {
    request
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {}", value.redacted()))
        .collect()
}

fn body(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

#[test]
fn a_call_is_run_through_any_client_and_read_as_one_answer() {
    let call = Api::anthropic().key(key()).unwrap().call(&ask()).unwrap();
    let reply = json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "model-1-20261101",
        "content": [
            { "type": "thinking", "thinking": "", "signature": "x" },
            { "type": "text", "text": "{\"priority\":\"high\"}" }
        ],
        "stop_reason": "end_turn",
        "usage": { "input_tokens": 20, "output_tokens": 6, "cache_read_input_tokens": 100 }
    });
    let http = ScriptedHttp::default().answering(
        Method::Post,
        "https://api.anthropic.com/v1/messages",
        Response::new(200, Headers::new(), reply.to_string()),
    );
    let answer = answered(run(call, &http)).unwrap().unwrap();
    assert_eq!(answer.value(), &json!({ "priority": "high" }));
    assert_eq!(
        answer.usage().map(|usage| (usage.input, usage.output)),
        Some((120, 6))
    );
    assert_eq!(answer.model(), Some("model-1-20261101"));
    http.finish().unwrap();
    let sent = http.sent();
    assert_eq!(
        headers(&sent[0]),
        [
            "Content-Type: application/json",
            "Accept: application/json",
            "anthropic-version: 2026-10-21",
            "x-api-key: [REDACTED]",
        ]
    );
    assert_eq!(sent[0].most, Some(MOST_ANSWER_FOR_TEST));
}

/// What a request reads at most, by default.
const MOST_ANSWER_FOR_TEST: usize = crate::MOST_ANSWER_BYTES;

#[test]
fn an_ask_is_no_call_of_typesafe_or_of_a_model_a_host_runs() {
    for api in [Api::typesafe(), Api::workers_ai(), Api::spin()] {
        assert_eq!(
            api.call(&ask()).unwrap_err().reason(),
            Kind::Unsupported,
            "{:?}",
            api.provider()
        );
    }
    // What is wrong with the ask is told before the provider is.
    let empty = Ask::new("", schema(), 8).message(Message::user("hi"));
    assert_eq!(
        Api::typesafe().call(&empty).unwrap_err().reason(),
        Kind::BadModel
    );
}

#[test]
fn a_chat_format_changes_the_request_of_a_provider_that_takes_one_alone() {
    let apis = [
        Api::anthropic(),
        Api::openai(),
        Api::chat("https://llm.example").unwrap(),
        Api::gemini(),
        Api::bedrock("https://bedrock-runtime.us-east-1.amazonaws.com").unwrap(),
    ];
    for api in apis {
        let provider = api.provider();
        let sent = |format| {
            body(
                api.clone()
                    .chat_format(format)
                    .call(&ask())
                    .unwrap()
                    .request(),
            )
        };
        let held = sent(ChatFormat::JsonSchema);
        let told = sent(ChatFormat::Told);
        assert_eq!(held != told, provider.takes_chat_format(), "{provider:?}");
    }
}

#[test]
fn nothing_answering_is_the_call_s_own_error() {
    let call = Api::openai().key(key()).unwrap().call(&ask()).unwrap();
    let http = ScriptedHttp::default().failing(
        Method::Post,
        "https://api.openai.com/v1/responses",
        UnansweredKind::TimedOut,
    );
    let error = answered(run(call, &http)).unwrap().unwrap_err();
    assert_eq!(error.reason(), Kind::Unanswered(UnansweredKind::TimedOut));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_bedrock_request_without_a_key_carries_no_credential_for_its_caller_to_sign() {
    let api = Api::bedrock("https://bedrock-runtime.eu-west-1.amazonaws.com").unwrap();
    let model = Ask::new(
        "arn:aws:bedrock:eu-west-1:123456789012:application-inference-profile/a:1",
        schema(),
        64,
    )
    .message(Message::user("Hi"));
    let call = api.call(&model).unwrap();
    assert_eq!(
        call.request().url.expose().as_str(),
        "https://bedrock-runtime.eu-west-1.amazonaws.com/model/arn%3Aaws%3Abedrock%3Aeu-west-1%3A123456789012%3Aapplication-inference-profile%2Fa%3A1/converse"
    );
    assert_eq!(
        headers(call.request()),
        ["Content-Type: application/json", "Accept: application/json"]
    );
    let keyed = api.key(key()).unwrap().call(&model).unwrap();
    assert_eq!(
        headers(keyed.request()).last().map(String::as_str),
        Some("Authorization: Bearer [REDACTED]")
    );
    assert_eq!(keyed.provider(), Provider::Bedrock);
}

#[test]
fn a_key_goes_in_the_header_the_caller_names() {
    let api = Api::chat("https://models.example/openai/v1")
        .unwrap()
        .key(key())
        .unwrap()
        .key_header("api-key");
    let call = api.call(&ask()).unwrap();
    assert_eq!(
        headers(call.request()).last().map(String::as_str),
        Some("api-key: [REDACTED]")
    );
    let shown = format!("{call:?}");
    assert!(!shown.contains("not-shown"), "{shown}");
    let keyless = Api::chat("http://localhost:11434/v1")
        .unwrap()
        .call(&ask())
        .unwrap();
    assert_eq!(headers(keyless.request()).len(), 2);
}

#[test]
fn an_ask_no_provider_takes_is_refused_before_anything_is_written() {
    let api = Api::openai();
    let refused = |ask: &Ask| api.call(ask).unwrap_err().reason();
    let base = || Ask::new("m", schema(), 8);
    assert_eq!(refused(&base()), Kind::BadMessages);
    assert_eq!(
        refused(&base().message(Message::model("hi"))),
        Kind::BadMessages
    );
    assert_eq!(
        refused(
            &base()
                .message(Message::user("a"))
                .message(Message::user("b"))
        ),
        Kind::BadMessages
    );
    assert_eq!(
        refused(
            &base()
                .message(Message::user("a"))
                .message(Message::model("b"))
        ),
        Kind::BadMessages
    );
    assert_eq!(
        refused(&base().message(Message::user(""))),
        Kind::BadMessages
    );
    let picture = Image::new(ImageType::Png, vec![1]);
    assert_eq!(
        refused(
            &base()
                .message(Message::user("a"))
                .message(Message::model("b").image(picture.clone()))
                .message(Message::user("c"))
        ),
        Kind::BadMessages
    );
    assert_eq!(
        refused(&base().message(Message::user("a").image(Image::new(ImageType::Png, vec![])))),
        Kind::BadMessages
    );
    let hi = || Message::user("hi");
    for model in ["", ".", "..", "a\nb", &"m".repeat(crate::MOST_MODEL + 1)] {
        let ask = Ask::new(model, schema(), 8).message(hi());
        assert_eq!(refused(&ask), Kind::BadModel, "{model:?}");
    }
    let longest = Ask::new("m".repeat(crate::MOST_MODEL), schema(), 8).message(hi());
    assert!(api.call(&longest).is_ok());
    assert_eq!(
        refused(&Ask::new("m", schema(), 0).message(hi())),
        Kind::BadSetting
    );
    for degree in [-0.1, 2.1, f64::NAN] {
        let ask = base().message(hi()).temperature(degree);
        assert_eq!(refused(&ask), Kind::BadSetting, "{degree}");
    }
    let warm = base().message(hi()).temperature(0.5);
    assert!(api.call(&warm).is_ok());
    assert_eq!(
        Api::anthropic().call(&warm).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert!(
        api.call(&base().message(hi().image(picture))).is_ok(),
        "an image beside a text in the user's message"
    );
}

#[test]
fn an_image_is_written_each_provider_s_way() {
    let picture = Image::new(ImageType::Webp, b"RIFF".to_vec());
    assert_eq!(format!("{picture:?}"), "Image { kind: Webp, bytes: 4 }");
    let ask = Ask::new("m", schema(), 8).message(Message::user("What is it?").image(picture));
    let sent = |api: Api| body(api.call(&ask).unwrap().request());
    let anthropic = sent(Api::anthropic());
    assert_eq!(
        anthropic["messages"][0]["content"][1],
        json!({ "type": "image", "source": { "type": "base64", "media_type": "image/webp", "data": "UklGRg==" } })
    );
    let openai = sent(Api::openai());
    assert_eq!(
        openai["input"][0]["content"][1],
        json!({ "type": "input_image", "image_url": "data:image/webp;base64,UklGRg==" })
    );
    let chat = sent(Api::chat("http://localhost:1234/v1").unwrap());
    assert_eq!(
        chat["messages"][0]["content"][1],
        json!({ "type": "image_url", "image_url": { "url": "data:image/webp;base64,UklGRg==" } })
    );
    let gemini = sent(Api::gemini());
    assert_eq!(
        gemini["contents"][0]["parts"][1],
        json!({ "inlineData": { "mimeType": "image/webp", "data": "UklGRg==" } })
    );
    let bedrock = sent(Api::bedrock("https://bedrock-runtime.us-east-1.amazonaws.com").unwrap());
    assert_eq!(
        bedrock["messages"][0]["content"][1],
        json!({ "image": { "format": "webp", "source": { "bytes": "UklGRg==" } } })
    );
    let names: Vec<&str> = ImageType::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(names, ["png", "jpeg", "gif", "webp"]);
    for kind in ImageType::ALL {
        assert_eq!(ImageType::named(kind.name()), Some(kind));
    }
    assert_eq!(ImageType::named("image/png"), None);
    assert_eq!(ImageType::nearest("jpg"), Some(ImageType::Jpeg));
}

#[test]
fn an_answer_longer_than_is_read_or_not_utf8_is_refused() {
    let call = Api::gemini().call(&ask()).unwrap();
    let cut = Response::new(200, Headers::new(), "{}").within(1);
    let refused = call.read(&cut).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(1)));
    assert_eq!(
        refused.to_string(),
        "the provider's answer is longer than is read, which is 1 byte"
    );
    // An answer read within no limit names none.
    let unbound = Response {
        body: None,
        ..Response::new(200, Headers::new(), "{}")
    };
    let refused = call.read(&unbound).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, None));
    assert_eq!(
        refused.to_string(),
        "the provider's answer is longer than is read"
    );
    // A body kept whole but longer than the limits read names theirs.
    let small = Api::gemini()
        .limits(crate::Limits::default().answer(1))
        .call(&ask())
        .unwrap();
    let over = Response::new(200, Headers::new(), "{}");
    assert_eq!(small.read(&over).unwrap_err().most(), Some(1));
    let bytes = Response::new(200, Headers::new(), vec![0xff, 0xfe]);
    assert_eq!(call.read(&bytes).unwrap_err().reason(), Kind::Malformed);
    let deep = Api::gemini()
        .limits(crate::Limits::default().depth(2))
        .call(&ask())
        .unwrap();
    let nested = Response::new(200, Headers::new(), r#"{"candidates":[{}]}"#);
    assert_eq!(deep.read(&nested).unwrap_err().reason(), Kind::TooDeep);
}

#[test]
fn a_refusal_quotes_the_model_s_words_and_an_answer_cut_off_does_not() {
    let quoted = |call: &Call, body: &str| {
        let error = call
            .read(&Response::new(200, Headers::new(), body.to_owned()))
            .unwrap_err();
        (
            error.reason(),
            error.said().map(|said| said.as_str().to_owned()),
        )
    };
    let anthropic = Api::anthropic().call(&ask()).unwrap();
    let stopped = |stop: &str| {
        json!({
            "model": "m", "content": [{ "type": "text", "text": "I won't." }], "stop_reason": stop
        })
        .to_string()
    };
    assert_eq!(
        quoted(&anthropic, &stopped("refusal")),
        (Kind::Refused, Some("I won't.".to_owned()))
    );
    assert_eq!(
        quoted(&anthropic, &stopped("max_tokens")),
        (Kind::CutOff, None)
    );
    // Bedrock's word is the answer, though what the model wrote reads as
    // JSON that meets the schema.
    let bedrock = Api::bedrock("https://bedrock-runtime.us-east-1.amazonaws.com")
        .unwrap()
        .call(&ask())
        .unwrap();
    let malformed = r#"{"output":{"message":{"content":[{"text":"{\"priority\":\"low\"}"}]}},"stopReason":"malformed_model_output"}"#;
    assert_eq!(
        quoted(&bedrock, malformed),
        (Kind::NotJson, Some(r#"{"priority":"low"}"#.to_owned()))
    );
}

/// A recorded answer of each provider, each of which reads as an answer.
fn recorded() -> Vec<(Api, &'static str)> {
    vec![
        (
            Api::anthropic(),
            r#"{"model":"m","content":[{"type":"text","text":"{\"priority\":\"low\"}"}],"stop_reason":"end_turn","usage":{"input_tokens":1,"output_tokens":1}}"#,
        ),
        (
            Api::openai(),
            r#"{"model":"m","status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"{\"priority\":\"low\"}"}]}],"usage":{"input_tokens":1,"output_tokens":1}}"#,
        ),
        (
            Api::chat("http://localhost:8000/v1").unwrap(),
            r#"{"model":"m","choices":[{"message":{"content":"{\"priority\":\"low\"}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#,
        ),
        (
            Api::gemini(),
            r#"{"candidates":[{"content":{"parts":[{"text":"{\"priority\":\"low\"}"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":1,"candidatesTokenCount":1}}"#,
        ),
        (
            Api::bedrock("https://bedrock-runtime.us-east-1.amazonaws.com").unwrap(),
            r#"{"output":{"message":{"content":[{"text":"{\"priority\":\"low\"}"}]}},"stopReason":"end_turn","usage":{"inputTokens":1,"outputTokens":1}}"#,
        ),
    ]
}

#[test]
fn a_damaged_answer_never_panics_and_is_an_answer_or_a_known_refusal() {
    for (api, good) in recorded() {
        let call = api.call(&ask()).unwrap();
        let read = |bytes: &[u8]| call.read(&Response::new(200, Headers::new(), bytes.to_vec()));
        assert!(read(good.as_bytes()).is_ok(), "{good}");
        Mutator::new(0x11_4d)
            .text()
            .check(
                [(api.provider().name(), good.as_bytes())],
                |bytes| match read(bytes) {
                    Ok(answer) if schema().check(answer.value()).is_ok() => Ok(()),
                    Ok(answer) => Err(format!("an answer off the schema: {:?}", answer.value())),
                    Err(error) if !error.reason().unasked() => Ok(()),
                    Err(error) => Err(format!("a refusal of the caller's input: {error}")),
                },
            )
            .unwrap();
    }
}

#[test]
fn an_ask_shows_no_word_of_its_prompt() {
    let ask = Ask::new("model-1", schema(), 64)
        .system("Use the key sk-very-secret.")
        .message(
            Message::user("my password is hunter2")
                .image(Image::new(ImageType::Png, vec![1, 2, 3])),
        );
    let shown = format!("{ask:?}");
    for word in ["sk-very-secret", "hunter2"] {
        assert!(!shown.contains(word), "{shown}");
    }
    assert_eq!(
        shown,
        "Ask { model: \"model-1\", system: Some(27), messages: [Message { role: User, \
         parts: [Text { characters: 22 }, Image { kind: Png, bytes: 3 }] }], \
         schema: \"answer\", most_tokens: 64, temperature: None }"
    );
}

/// A message is its parts in the order they were given, its texts joined
/// with a blank line where a provider takes a text alone, and each part
/// says what it is as the providers write it.
#[test]
fn a_message_holds_its_parts_in_order_and_names_them() {
    let picture = Image::new(ImageType::Gif, vec![1]);
    let message = Message::user("a").image(picture).text("b");
    assert_eq!(message.parts().len(), 3);
    assert_eq!(message.joined(), "a\n\nb");
    assert!(!message.plain());
    assert_eq!([Role::User, Role::Model].map(Role::name), ["user", "model"]);
    let types: Vec<&str> = ImageType::ALL
        .iter()
        .map(|kind| kind.media_type())
        .collect();
    assert_eq!(
        types,
        ["image/png", "image/jpeg", "image/gif", "image/webp"]
    );
}
