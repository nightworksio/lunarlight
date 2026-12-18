//! The adapter's checks, as a component Spin serves, which `component.rs`
//! runs in Spin over a model server of the test's own: a model that
//! answers within the schema, one asked with a sampling of the caller's,
//! one that answers no JSON, one whose server fails, and one the manifest
//! does not let the component use.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use lunarlight_llm::{Api, Ask, Infer, Inference, Kind, Message, Schema, Usage};
    use lunarlight_llm_spin::{Sampling, SpinLlm};
    use lunarlight_testkit::hosted;
    use serde_json::json;
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};

    struct Component;

    impl Guest for Component {
        /// Runs the checks, and answers what failed.
        fn handle(_: IncomingRequest, out: ResponseOutparam) {
            hosted::serve(out, checks());
        }
    }

    /// The inference of `api` asking `model` how urgent a message is, at
    /// `temperature` where one is given.
    fn inference(api: &Api, model: &str, temperature: Option<f64>) -> Result<Inference, String> {
        let schema = Schema::new(json!({
            "type": "object",
            "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
            "required": ["priority"],
            "additionalProperties": false
        }))
        .map_err(|error| error.to_string())?;
        let ask = Ask::new(model, schema, 48).message(Message::user("The site is down."));
        let ask = match temperature {
            Some(temperature) => ask.temperature(temperature),
            None => ask,
        };
        api.infer(&ask).map_err(|error| error.to_string())
    }

    /// What `spin` answers of `model`, held to the schema, with the tokens
    /// the server counted.
    async fn answers(spin: &SpinLlm, model: &str, temperature: Option<f64>) -> Result<(), String> {
        let inference = inference(&Api::spin(), model, temperature)?;
        let answer = spin
            .infer(&inference)
            .await
            .map_err(|error| format!("{model}: {error}"))?;
        let counted = Some(Usage {
            input: 12,
            output: 5,
        });
        if answer.value() == &json!({ "priority": "high" }) && answer.usage() == counted {
            Ok(())
        } else {
            Err(format!("{model} answered {answer:?}"))
        }
    }

    /// Whether `model` is refused as `wanted`.
    async fn refused(model: &str, wanted: Kind) -> Result<(), String> {
        let inference = inference(&Api::spin(), model, None)?;
        match SpinLlm::new().infer(&inference).await {
            Err(error) if error.reason() == wanted => Ok(()),
            other => Err(format!(
                "{model} was answered {other:?}, not refused as {wanted:?}"
            )),
        }
    }

    /// An inference of another host's model is not handed to the interface.
    async fn elsewhere() -> Result<(), String> {
        let inference = inference(&Api::workers_ai(), "llama2-chat", None)?;
        match SpinLlm::new().infer(&inference).await {
            Err(error) if error.reason() == Kind::Unsupported => Ok(()),
            other => Err(format!("Workers AI's inference was answered {other:?}")),
        }
    }

    /// What failed of the checks. What the server was sent is checked by
    /// `spin.mjs`, which serves it.
    async fn checks() -> String {
        let sampling = Sampling {
            repeat_penalty: 1.0,
            repeat_penalty_last_n: 8,
            temperature: 0.25,
            top_k: 5,
            top_p: 0.5,
        };
        hosted::said([
            answers(&SpinLlm::new(), "llama2-chat", None).await,
            answers(
                &SpinLlm::new().sampling(sampling),
                "llama2-sampled",
                Some(0.5),
            )
            .await,
            refused("llama2-rambles", Kind::NotJson).await,
            refused("llama2-broken", Kind::ServerError).await,
            refused("llama2-forbidden", Kind::Rejected).await,
            elsewhere().await,
        ])
    }

    wasip2::http::proxy::export!(Component);
}
