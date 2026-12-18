use serde_json::json;

use super::*;
use crate::ask::{Image, ImageType, Message};
use crate::testing::schema;

fn ask(model: &str) -> Ask {
    Ask::new(model, schema(), 64)
        .system("Say how urgent the secret-incident is.")
        .message(Message::user("The site is down: sk-live-not-shown."))
}

#[test]
fn workers_ai_is_handed_the_model_and_its_inputs() {
    let model = "@cf/meta/llama-3.3-70b-instruct-fp8-fast";
    let inference = Api::workers_ai()
        .infer(&ask(model).temperature(0.5))
        .unwrap();
    assert_eq!(inference.provider(), Provider::WorkersAi);
    assert_eq!(inference.model(), model);
    assert_eq!(inference.prompt(), None);
    assert_eq!(inference.most_tokens(), 64);
    assert_eq!(inference.temperature(), Some(0.5));
    assert_eq!(inference.read_within(), Limits::new());
    let inputs = inference.inputs().unwrap();
    assert_eq!(inputs.get("model"), None);
    assert_eq!(inputs["max_tokens"], json!(64));
    assert_eq!(inputs["temperature"], json!(0.5));
    assert_eq!(
        inputs["response_format"],
        json!({ "type": "json_schema", "json_schema": schema().value() })
    );
    // A model known to take `OpenAI`'s shape is asked in it by name.
    let named = Api::workers_ai()
        .chat_format(ChatFormat::JsonSchema)
        .infer(&ask("@cf/openai/gpt-oss-120b"))
        .unwrap();
    assert_eq!(
        named.inputs().unwrap()["response_format"],
        json!({
            "type": "json_schema",
            "json_schema": { "name": schema().name(), "strict": true, "schema": schema().value() }
        })
    );
}

#[test]
fn a_schema_json_mode_could_not_meet_is_no_json_and_no_failure_on_its_side() {
    let workers = Api::workers_ai().infer(&ask("m")).unwrap();
    for thrown in [
        "AiError: JSON Mode couldn't be met",
        "InferenceUpstreamError: JSON Mode couldn't be met",
        "json mode couldn't be met",
    ] {
        let error = workers.failed(thrown);
        assert_eq!(error.reason(), Kind::NotJson, "{thrown}");
        assert_eq!(error.status(), None, "{thrown}");
    }
    assert_eq!(
        workers.failed("AiError: JSON Mode is down").reason(),
        Kind::ServerError
    );
}

#[test]
fn a_chat_format_changes_what_a_host_is_handed_where_it_takes_one_alone() {
    for api in [Api::workers_ai(), Api::spin()] {
        let provider = api.provider();
        let handed = |format| {
            let inference = api.clone().chat_format(format).infer(&ask("m")).unwrap();
            (
                inference.inputs().cloned(),
                inference.prompt().map(str::to_owned),
            )
        };
        let held = handed(ChatFormat::JsonSchema);
        let told = handed(ChatFormat::Told);
        assert_eq!(held != told, provider.takes_chat_format(), "{provider:?}");
    }
}

#[test]
fn spin_is_handed_one_prompt_and_its_parameters() {
    let inference = Api::spin().infer(&ask("llama2-chat")).unwrap();
    assert_eq!(inference.provider(), Provider::Spin);
    assert_eq!(inference.inputs(), None);
    assert_eq!(inference.temperature(), None);
    let prompt = inference.prompt().unwrap();
    assert_eq!(
        prompt,
        format!(
            "Say how urgent the secret-incident is.\n\n{}\n{}\n\nThe site is down: sk-live-not-shown.",
            crate::SCHEMA_TOLD,
            schema().canonical()
        )
    );
    // A message's texts are joined as one.
    let parts = Ask::new("llama2-chat", schema(), 8).message(Message::user("One.").text("Two."));
    let prompt = Api::spin().infer(&parts).unwrap();
    assert!(
        prompt.prompt().unwrap().ends_with("\n\nOne.\n\nTwo."),
        "{prompt:?}"
    );
}

#[test]
fn spin_takes_one_message_of_text_alone() {
    let turns = ask("m")
        .message(Message::model("{}"))
        .message(Message::user("Again."));
    assert_eq!(
        Api::spin().infer(&turns).unwrap_err().reason(),
        Kind::Unsupported
    );
    let pictured = Ask::new("m", schema(), 8)
        .message(Message::user("See.").image(Image::new(ImageType::Png, vec![1])));
    assert_eq!(
        Api::spin().infer(&pictured).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert!(Api::workers_ai().infer(&pictured).is_ok());
}

#[test]
fn only_a_model_a_host_runs_is_inferred() {
    for api in [
        Api::anthropic(),
        Api::openai(),
        Api::gemini(),
        Api::typesafe(),
        Api::chat("http://localhost:1/v1").unwrap(),
        Api::bedrock("https://bedrock-runtime.us-east-1.amazonaws.com").unwrap(),
    ] {
        assert_eq!(
            api.infer(&ask("m")).unwrap_err().reason(),
            Kind::Unsupported,
            "{:?}",
            api.provider()
        );
    }
    // What is wrong with the ask is told before the provider is.
    let empty = Ask::new("m", schema(), 0).message(Message::user("hi"));
    assert_eq!(
        Api::openai().infer(&empty).unwrap_err().reason(),
        Kind::BadSetting
    );
}

#[test]
fn an_inference_shows_no_prompt() {
    for api in [Api::workers_ai(), Api::spin()] {
        let shown = format!("{:?}", api.infer(&ask("m")).unwrap());
        assert!(!shown.contains("not-shown"), "{shown}");
        assert!(!shown.contains("secret-incident"), "{shown}");
        assert!(shown.contains("model: \"m\""), "{shown}");
    }
}

#[test]
fn what_a_binding_handed_back_is_read_within_the_limits() {
    let small = Api::spin().limits(Limits::new().answer(8));
    let inference = small.infer(&ask("m")).unwrap();
    let refused = inference.read(br#"{"priority":"high"}"#).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(8)));
    let exact = Api::spin()
        .limits(Limits::new().answer(19))
        .infer(&ask("m"))
        .unwrap();
    assert!(exact.read(br#"{"priority":"high"}"#).is_ok());
    for api in [Api::workers_ai(), Api::spin()] {
        let inference = api.infer(&ask("m")).unwrap();
        assert_eq!(
            inference
                .read(b"{\"priority\":\"hi\xffgh\"}")
                .unwrap_err()
                .reason(),
            Kind::Malformed
        );
    }
}

#[test]
fn a_count_handed_over_is_kept_over_the_answer_s_own() {
    let inference = Api::workers_ai().infer(&ask("m")).unwrap();
    let answered =
        br#"{"response":{"priority":"low"},"usage":{"prompt_tokens":4,"completion_tokens":2}}"#;
    assert_eq!(
        inference.read(answered).unwrap().usage(),
        Some(Usage {
            input: 4,
            output: 2
        })
    );
    let counted = Usage {
        input: 9,
        output: 3,
    };
    let answer = inference.read_counted(answered, counted).unwrap();
    assert_eq!(answer.usage(), Some(counted));
    assert_eq!(answer.value(), &json!({ "priority": "low" }));
    // An answer refused keeps the count, as it is paid for all the same.
    let spin = Api::spin().infer(&ask("m")).unwrap();
    let refused = spin.read_counted(b"I cannot.", counted).unwrap_err();
    assert_eq!(refused.reason(), Kind::NotJson);
    assert_eq!(refused.usage(), Some(counted));
}

#[test]
fn what_a_binding_threw_is_told_by_its_kind_and_quoted_withheld() {
    let workers = Api::workers_ai()
        .limits(Limits::new().excerpt(40))
        .infer(&ask("m"))
        .unwrap();
    let error = workers.failed("AiError: 3040: Capacity temporarily exceeded, please try again.");
    assert_eq!(error.reason(), Kind::Overloaded);
    assert_eq!(error.status(), None);
    assert_eq!(
        error.said().map(|said| said.as_str().chars().count()),
        Some(40)
    );
    let spin = Api::spin().infer(&ask("m")).unwrap();
    let error = spin.failed("runtime-error(\"no model at password=hunter2\")");
    assert_eq!(error.reason(), Kind::ServerError);
    let said = error.said().unwrap().as_str();
    assert!(!said.contains("hunter2"), "{said}");
    let silent = Api::spin()
        .limits(Limits::new().excerpt(0))
        .infer(&ask("m"))
        .unwrap();
    assert_eq!(silent.failed("model-not-supported").said(), None);
}
