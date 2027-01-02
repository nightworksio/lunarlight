//! A host that runs models beside its caller, answering what a test
//! scripted.

use lunarlight_llm::{Answer, Infer, InferError, Inference, Kind, Usage};

use crate::awaited::awaited;
use crate::script::{Script, ScriptError};

/// An [`Infer`] that answers the inferences a test scripted, each once, and
/// keeps every inference it was asked.
///
/// An inference is known by its model's id. What is scripted for it is what
/// the host's binding does: hand back bytes, which the inference reads as
/// an adapter reads them, so the answer is bounded and held to the schema
/// as a real host's is; throw words, which the inference tells the kind of;
/// or fail with an error the test made whole.
///
/// An inference nobody waits for is not asked, as with a real host, and is not
/// kept.
///
/// An inference that was not scripted is refused with
/// [`Kind::Unsupported`], as a host refuses a model it does not run, and the
/// code under test may well carry on after that. So a test ends with
/// [`finish`](Self::finish), which fails on it.
///
/// ```
/// use lunarlight_llm::{InferError, Kind};
/// use lunarlight_testkit::ScriptedInfer;
///
/// let host = ScriptedInfer::default()
///     .answering("@cf/meta/llama-3.1-8b-instruct", r#"{"response":{"priority":"high"}}"#)
///     .failing("llama2-chat", InferError::new(Kind::Overloaded));
/// // What is tested is handed `&host` here, and asks once.
/// # assert!(host.finish().is_err());
/// ```
#[derive(Debug, Default)]
pub struct ScriptedInfer(Script<Exchange, Inference>);

#[derive(Debug)]
struct Exchange {
    model: String,
    reply: Reply,
}

/// What the host's binding does with an inference.
#[derive(Debug)]
enum Reply {
    /// Hands back these bytes, with the tokens the host counted apart from
    /// them where it counts them.
    Handed(Vec<u8>, Option<Usage>),
    /// Throws these words.
    Threw(String),
    /// Fails with this error, as it is.
    Failed(InferError),
}

impl ScriptedInfer {
    /// The same host, its binding handing back `answered` to an inference
    /// of `model`, read with [`Inference::read`].
    #[must_use]
    pub fn answering(self, model: &str, answered: impl Into<Vec<u8>>) -> Self {
        self.with(model, Reply::Handed(answered.into(), None))
    }

    /// The same host, its binding handing back `answered` to an inference
    /// of `model` and counting `usage` apart from it, read with
    /// [`Inference::read_counted`].
    #[must_use]
    pub fn counting(self, model: &str, answered: impl Into<Vec<u8>>, usage: Usage) -> Self {
        self.with(model, Reply::Handed(answered.into(), Some(usage)))
    }

    /// The same host, its binding throwing `said` at an inference of
    /// `model`, told by [`Inference::failed`].
    #[must_use]
    pub fn throwing(self, model: &str, said: impl Into<String>) -> Self {
        self.with(model, Reply::Threw(said.into()))
    }

    /// The same host, failing an inference of `model` with `error` as it is.
    #[must_use]
    pub fn failing(self, model: &str, error: InferError) -> Self {
        self.with(model, Reply::Failed(error))
    }

    fn with(self, model: &str, reply: Reply) -> Self {
        let exchange = Exchange {
            model: model.to_owned(),
            reply,
        };
        self.0.plan(model.to_owned(), exchange);
        self
    }

    /// Every inference it was asked, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<Inference> {
        self.0.asked()
    }

    /// Whether it was asked each inference that was scripted and no other.
    ///
    /// # Errors
    ///
    /// The model of each inference that was one and not the other.
    pub fn finish(&self) -> Result<(), ScriptError> {
        self.0.finish()
    }

    /// The answer to `inference`.
    fn answer(&self, inference: &Inference) -> Result<Answer, InferError> {
        let model = inference.model();
        let is = |one: &Exchange| one.model == model;
        let Some(Exchange { reply, .. }) = self.0.take(model.to_owned(), inference.clone(), is)
        else {
            return Err(InferError::new(Kind::Unsupported));
        };
        match reply {
            Reply::Handed(answered, None) => inference.read(&answered),
            Reply::Handed(answered, Some(usage)) => inference.read_counted(&answered, usage),
            Reply::Threw(said) => Err(inference.failed(&said)),
            Reply::Failed(error) => Err(error),
        }
    }
}

impl Infer for ScriptedInfer {
    async fn infer(&self, inference: &Inference) -> Result<Answer, InferError> {
        awaited(|| self.answer(inference)).await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_llm::{Api, Ask, DynInfer, Message, Schema};
    use serde_json::json;

    use super::*;
    use crate::answered;

    fn inference(api: &Api, model: &str) -> Inference {
        let schema = Schema::new(json!({
            "type": "object",
            "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
            "required": ["priority"],
            "additionalProperties": false
        }))
        .unwrap();
        let ask = Ask::new(model, schema, 16).message(Message::user("The site is down."));
        api.infer(&ask).unwrap()
    }

    fn asked(host: &impl Infer, inference: &Inference) -> Result<Answer, InferError> {
        answered(host.infer(inference)).unwrap()
    }

    #[test]
    fn what_a_binding_hands_back_is_read_and_held_to_the_schema() {
        let workers = inference(&Api::workers_ai(), "m");
        let host = ScriptedInfer::default()
            .answering("m", r#"{"response":{"priority":"high"}}"#)
            .answering("m", r#"{"response":{"priority":"soon"}}"#);
        // One nobody waits for takes no answer.
        drop(host.infer(&workers));
        let answer = asked(&host, &workers).unwrap();
        assert_eq!(answer.value(), &json!({ "priority": "high" }));
        assert_eq!(answer.usage(), None);
        let off = asked(&host, &workers).unwrap_err();
        assert_eq!(off.reason(), Kind::OffSchema);
        assert_eq!(host.asked(), [workers.clone(), workers]);
        assert_eq!(host.finish(), Ok(()));
    }

    #[test]
    fn a_count_the_host_makes_apart_is_kept() {
        let spin = inference(&Api::spin(), "llama2-chat");
        let usage = Usage {
            input: 12,
            output: 3,
        };
        let host = ScriptedInfer::default().counting("llama2-chat", r#"{"priority":"low"}"#, usage);
        let answer = asked(&host, &spin).unwrap();
        assert_eq!(answer.value(), &json!({ "priority": "low" }));
        assert_eq!(answer.usage(), Some(usage));
        assert_eq!(host.finish(), Ok(()));
    }

    #[test]
    fn what_a_binding_throws_is_told_by_its_kind_and_an_error_is_handed_on_whole() {
        let workers = inference(&Api::workers_ai(), "m");
        let error = InferError::new(Kind::RateLimited);
        let host = ScriptedInfer::default()
            .throwing("m", "AiError: 3040: Capacity temporarily exceeded")
            .failing("m", error.clone());
        let thrown = asked(&host, &workers).unwrap_err();
        assert_eq!(thrown.reason(), Kind::Overloaded);
        assert!(thrown.said().is_some());
        assert_eq!(asked(&host, &workers), Err(error));
        assert_eq!(host.finish(), Ok(()));
    }

    #[test]
    fn an_inference_not_scripted_is_refused_and_finish_names_both_sides() {
        let other = inference(&Api::workers_ai(), "other");
        let host = ScriptedInfer::default().answering("m", "{}");
        let refused = asked(&host, &other).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
        assert_eq!(host.asked(), [other]);
        let strayed = host.finish().unwrap_err().to_string();
        assert_eq!(
            strayed,
            "what was asked is not what was scripted\n\
             - asked, and not scripted: other\n\
             - scripted, and not asked: m"
        );
    }

    #[test]
    fn it_answers_as_an_object_and_shows_no_prompt() {
        let workers = inference(&Api::workers_ai(), "m");
        let host = ScriptedInfer::default().answering("m", r#"{"response":{"priority":"low"}}"#);
        let object: &dyn DynInfer = &host;
        let answer = answered(object.infer_boxed(&workers)).unwrap().unwrap();
        assert_eq!(answer.value(), &json!({ "priority": "low" }));
        let shown = format!("{host:?}");
        assert!(!shown.contains("The site is down"), "{shown}");
        host.finish().unwrap();
    }
}
