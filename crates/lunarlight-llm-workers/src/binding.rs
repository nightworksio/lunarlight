//! Workers AI, through its binding.

use std::fmt;
use std::future::Future;

use js_sys::JSON;
use lunarlight_llm::{Answer, Infer, InferError, Inference, Kind};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    type Ai;

    #[wasm_bindgen(method, catch)]
    async fn run(this: &Ai, model: &str, inputs: JsValue) -> Result<JsValue, JsValue>;
}

/// What is said of a binding that hands back nothing JSON can write.
const UNWRITTEN: &str = "the Workers AI binding handed back what JSON does not write";

/// What is said of what a binding threw that is no error and no text,
/// which may be anything, so nothing of it is told.
const UNSAID: &str = "the Workers AI binding threw what is no error";

/// The models Cloudflare Workers AI runs, through the binding a Worker has
/// to it.
///
/// An [`Inference`] of [`Api::workers_ai`](lunarlight_llm::Api::workers_ai)
/// is answered: its model and its inputs are handed to `run`, and what the
/// binding resolves to is written as JSON and read as `Inference::read`
/// reads it, within the inference's limits. What the binding throws is told
/// by its kind as `Inference::failed` tells it, Workers AI's error number
/// first.
pub struct WorkersAi {
    binding: SendWrapper<Ai>,
}

impl WorkersAi {
    /// The models that `binding` runs, as the Worker's `env` holds it, such
    /// as `env.AI`.
    ///
    /// It is used on the thread it was made on, which in a Worker is the only one.
    #[must_use]
    pub fn new(binding: JsValue) -> Self {
        Self {
            binding: SendWrapper::new(binding.unchecked_into()),
        }
    }
}

impl fmt::Debug for WorkersAi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkersAi").finish_non_exhaustive()
    }
}

impl Infer for WorkersAi {
    fn infer(
        &self,
        inference: &Inference,
    ) -> impl Future<Output = Result<Answer, InferError>> + Send {
        let binding = self.binding.clone();
        SendWrapper::new(async move {
            let Some(inputs) = inference.inputs() else {
                return Err(InferError::new(Kind::Unsupported));
            };
            let thrown = |thrown: JsValue| inference.failed(&words(&thrown));
            let inputs = JSON::parse(&inputs.to_string()).map_err(thrown)?;
            let ran = binding
                .run(inference.model(), inputs)
                .await
                .map_err(thrown)?;
            let written = JSON::stringify(&ran).map_err(thrown)?;
            let written = JsValue::from(written)
                .as_string()
                .ok_or_else(|| inference.failed(UNWRITTEN))?;
            inference.read(written.as_bytes())
        })
    }
}

/// What `thrown` says: an error's name and its message, as `String(error)`
/// writes them, before which Workers AI writes no number and after which it
/// writes its own; a text thrown as it is; and nothing of anything else.
fn words(thrown: &JsValue) -> String {
    match thrown.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.to_string()),
        None => thrown.as_string().unwrap_or_else(|| UNSAID.to_owned()),
    }
}
