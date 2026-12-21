//! Messages sent to Workers Queues, through a Worker's producer bindings.

use std::fmt;
use std::future::Future;

use js_sys::{Array, Object, Reflect};
use lunarlight_moth_queue::{Outgoing, QueueName, Sender, SenderError};
use lunarlight_store_js::message;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use worker::worker_sys::Queue;

use crate::plan::{Planned, batches};

/// The queues of Workers Queues an application sends to, each through the
/// producer binding the Worker has to it: `lunarlight-moth-queue`'s
/// [`Sender`] on this host.
///
/// A message is sent in the envelope `Outgoing::envelope` writes, as text,
/// held back the whole seconds its delay asks, rounded up; a sending is
/// split into the batches Workers Queues take, of a hundred messages and
/// 256 kB at most. It is used on the thread it was made on, which in a
/// Worker is the only one.
pub struct WorkersQueues {
    bound: Vec<(QueueName, SendWrapper<Queue>)>,
}

/// The queues by their names; a binding shows nothing more.
impl fmt::Debug for WorkersQueues {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&QueueName> = self.bound.iter().map(|(name, _)| name).collect();
        f.debug_struct("WorkersQueues")
            .field("queues", &names)
            .finish()
    }
}

impl WorkersQueues {
    /// The queues of `bound`, each with its producer binding.
    pub(crate) fn new(bound: Vec<(QueueName, JsValue)>) -> Self {
        let bound = bound
            .into_iter()
            .map(|(name, binding)| (name, SendWrapper::new(binding.unchecked_into())))
            .collect();
        Self { bound }
    }
}

impl Sender for WorkersQueues {
    fn send(
        &self,
        queue: &QueueName,
        messages: Vec<Outgoing>,
    ) -> impl Future<Output = Result<(), SenderError>> + Send {
        let binding = self
            .bound
            .iter()
            .find(|(name, _)| name == queue)
            .map(|(_, binding)| binding.clone());
        let queue = queue.clone();
        SendWrapper::new(async move {
            let Some(binding) = binding else {
                return Err(SenderError::refused(format!(
                    "the Worker sends to no queue `{queue}`"
                )));
            };
            let planned = messages
                .iter()
                .map(Planned::sent)
                .collect::<Result<Vec<_>, _>>()?;
            for batch in batches(planned)? {
                sent(&binding, &batch).await?;
            }
            Ok(())
        })
    }
}

/// Sends `batch` to `queue` in one `sendBatch`, each message as text and
/// held back its delay.
///
/// # Errors
///
/// [`SenderError::unavailable`] where the queue refused the batch or could
/// not be reached, with what it said.
pub(crate) async fn sent(queue: &Queue, batch: &[Planned]) -> Result<(), SenderError> {
    let messages = Array::new();
    for planned in batch {
        let one = Object::new();
        set(&one, "body", &JsValue::from_str(&planned.body))?;
        set(&one, "contentType", &JsValue::from_str("text"))?;
        if let Some(delay) = planned.delay_seconds() {
            set(&one, "delaySeconds", &JsValue::from(delay))?;
        }
        messages.push(&one);
    }
    let sending = queue
        .send_batch(messages, JsValue::UNDEFINED)
        .map_err(|thrown| unavailable(&thrown))?;
    JsFuture::from(sending)
        .await
        .map_err(|thrown| unavailable(&thrown))?;
    Ok(())
}

/// Sets `name` of `object` to `value`.
fn set(object: &Object, name: &str, value: &JsValue) -> Result<(), SenderError> {
    Reflect::set(object, &JsValue::from_str(name), value)
        .map(drop)
        .map_err(|thrown| unavailable(&thrown))
}

/// The queue could not take a batch, as `thrown` says; the error withholds
/// every credential in its words.
fn unavailable(thrown: &JsValue) -> SenderError {
    SenderError::unavailable(message(thrown))
}
