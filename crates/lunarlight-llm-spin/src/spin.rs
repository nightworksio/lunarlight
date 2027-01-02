//! Spin's `llm` interface. This file compiles only for a component.

use std::future::{Future, ready};

use lunarlight_llm::{Answer, Infer, InferError, Inference, Kind, Usage};

use crate::sampling::Sampling;

/// The host's `llm` interface, as `wit/` describes it.
mod host {
    wit_bindgen::generate!({ world: "llm", path: "wit", generate_all });
}

use host::fermyon::spin::llm;

/// The models Spin runs, through its `llm` interface.
///
/// An [`Inference`] of [`Api::spin`](lunarlight_llm::Api::spin) is
/// answered: its model and its prompt are handed to `infer`, with its most
/// tokens and the [`Sampling`], at the ask's temperature where it set one,
/// and the text the model generated is read as `Inference::read_counted`
/// reads it, with the tokens Spin counted. An error the interface returns
/// is told by its kind as `Inference::failed` tells it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpinLlm {
    sampling: Sampling,
}

impl SpinLlm {
    /// The models Spin runs, asked with Spin's own [`Sampling::SPIN`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sampling: Sampling::SPIN,
        }
    }

    /// The same, asked with `sampling`.
    #[must_use]
    pub const fn sampling(self, sampling: Sampling) -> Self {
        Self { sampling }
    }

    /// What the model `inference` asks answers.
    fn answer(&self, inference: &Inference) -> Result<Answer, InferError> {
        let Some(prompt) = inference.prompt() else {
            return Err(InferError::new(Kind::Unsupported));
        };
        let (most, sampling) = self.sampling.of(inference);
        let params = llm::InferencingParams {
            max_tokens: most,
            repeat_penalty: sampling.repeat_penalty,
            repeat_penalty_last_n_token_count: sampling.repeat_penalty_last_n,
            temperature: sampling.temperature,
            top_k: sampling.top_k,
            top_p: sampling.top_p,
        };
        match llm::infer(inference.model(), prompt, Some(params)) {
            Ok(inferred) => {
                let usage = Usage {
                    input: u64::from(inferred.usage.prompt_token_count),
                    output: u64::from(inferred.usage.generated_token_count),
                };
                inference.read_counted(inferred.text.as_bytes(), usage)
            }
            Err(error) => Err(inference.failed(&said(&error))),
        }
    }
}

impl Infer for SpinLlm {
    fn infer(
        &self,
        inference: &Inference,
    ) -> impl Future<Output = Result<Answer, InferError>> + Send {
        ready(self.answer(inference))
    }
}

/// What `error` says, its case named as the interface writes it, and what
/// the host said after it.
fn said(error: &llm::Error) -> String {
    match error {
        llm::Error::ModelNotSupported => "model-not-supported".to_owned(),
        llm::Error::RuntimeError(said) => format!("runtime-error: {said}"),
        llm::Error::InvalidInput(said) => format!("invalid-input: {said}"),
    }
}
