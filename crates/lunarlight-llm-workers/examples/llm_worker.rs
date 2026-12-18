//! The checks of the adapter, as a module for a Worker, which `workerd.rs`
//! runs inside workerd over a binding of the test's own: a model that
//! answers within the schema, one out of capacity, one that answers no
//! JSON, one whose JSON Mode could not meet the schema, and one that throws
//! what is no error, and how the binding is shown.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use lunarlight_llm::{Api, Ask, Infer, Inference, Kind, Message, Schema, Usage};
    use lunarlight_llm_workers::WorkersAi;
    use lunarlight_testkit::hosted::said;
    use serde_json::json;
    use wasm_bindgen::prelude::*;

    /// The inference of `api` asking `model` how urgent a message is.
    fn inference(api: &Api, model: &str) -> Result<Inference, String> {
        let schema = Schema::new(json!({
            "type": "object",
            "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
            "required": ["priority"],
            "additionalProperties": false
        }))
        .map_err(|error| error.to_string())?;
        let ask = Ask::new(model, schema, 16).message(Message::user("The site is down."));
        api.infer(&ask).map_err(|error| error.to_string())
    }

    /// The kind of the error the model `model` answers with through `ai`,
    /// or its answer.
    async fn kind(ai: &WorkersAi, model: &str) -> Result<Kind, String> {
        let inference = inference(&Api::workers_ai(), model)?;
        match ai.infer(&inference).await {
            Ok(answer) => Err(format!("{model} answered {:?}", answer.value())),
            Err(error) => Ok(error.reason()),
        }
    }

    async fn refused(ai: &WorkersAi, model: &str, wanted: Kind) -> Result<(), String> {
        match kind(ai, model).await? {
            found if found == wanted => Ok(()),
            found => Err(format!("{model} was refused as {found:?}, not {wanted:?}")),
        }
    }

    /// What the binding is handed is the inference's, the schema alone in
    /// its `response_format`, and what it resolves to is read within the
    /// schema, with what it counted.
    async fn answers(ai: &WorkersAi) -> Result<(), String> {
        let inference = inference(&Api::workers_ai(), "@cf/answers")?;
        let answer = ai
            .infer(&inference)
            .await
            .map_err(|error| error.to_string())?;
        let counted = Some(Usage {
            input: 4,
            output: 2,
        });
        if answer.value() == &json!({ "priority": "high" }) && answer.usage() == counted {
            Ok(())
        } else {
            Err(format!("@cf/answers answered {answer:?}"))
        }
    }

    /// An inference of another host's model is not handed to the binding.
    async fn elsewhere(ai: &WorkersAi) -> Result<(), String> {
        let inference = inference(&Api::spin(), "@cf/answers")?;
        match ai.infer(&inference).await {
            Err(error) if error.reason() == Kind::Unsupported => Ok(()),
            other => Err(format!("Spin's inference was answered {other:?}")),
        }
    }

    /// The binding is shown by its type alone: what it holds is the
    /// runtime's, and nothing of it is told.
    fn shown(ai: &WorkersAi) -> Result<(), String> {
        match format!("{ai:?}") {
            shown if shown == "WorkersAi { .. }" => Ok(()),
            shown => Err(format!("the binding was shown as {shown}")),
        }
    }

    /// Runs the checks over `ai`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(ai: JsValue) -> String {
        let ai = WorkersAi::new(ai);
        said([
            shown(&ai),
            answers(&ai).await,
            refused(&ai, "@cf/busy", Kind::Overloaded).await,
            refused(&ai, "@cf/rambles", Kind::NotJson).await,
            refused(&ai, "@cf/unmet", Kind::NotJson).await,
            refused(&ai, "@cf/throws-text", Kind::Rejected).await,
            refused(&ai, "@cf/throws-anything", Kind::ServerError).await,
            elsewhere(&ai).await,
        ])
    }
}
