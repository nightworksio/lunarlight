//! A batch of messages, each settled as its consumer said.

use js_sys::{ArrayBuffer, JSON, Object as Dictionary, Reflect};
use lunarlight_apart::apart;
use lunarlight_moth::Hold;
use lunarlight_moth_fetch_handler::{Build, Erased};
use wasm_bindgen::{JsCast, JsValue};
use worker::worker_sys::{Context, Message, MessageBatch, Queue};

use super::{Kept, afterwards, again};
use crate::pure::settle::{Consuming, First, Settled, letters};
use crate::pure::unserved::Unserved;
use crate::wasm::console::{said, thrown};
use crate::wasm::env::Env;
use crate::wasm::host::{Host, Worker, started};
use crate::wasm::sender::sent;

/// The Worker's `queue`: each message of `batch` handed to the consumer of
/// its queue in the application that `build` makes, and done with as it
/// said; and then the work the application does once it has handled them,
/// handed to `ctx`.
///
/// Each message is settled, and each letter sent, even after the runtime
/// threw at one: what was decided of the others stands, and is not spent
/// again on a batch delivered anew.
///
/// # Errors
///
/// An error saying that the application did not start, so that the
/// platform delivers the batch again; or the first that the runtime threw.
pub async fn queue<C, K, M, F>(
    build: F,
    batch: &MessageBatch,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let batch = again(batch);
    let ctx = again(ctx);
    apart(async move { queue_apart::<C, K, M, F>(build, &batch, env, &ctx).await }).await
}

/// What [`queue`] answers, in the turn of its own event.
async fn queue_apart<C, K, M, F>(
    build: F,
    batch: &MessageBatch,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let env = Env::new(env);
    let host = started(&env, &Erased::<F, Worker<C, K>, M>::new(build))
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    let queue = String::from(batch.queue()?);
    let messages: Vec<Message> = batch
        .messages()?
        .iter()
        .map(JsCast::unchecked_into)
        .collect();
    let app = Some(host.app.as_ref());
    let Some(queues) = host.app.queues() else {
        said(
            app,
            format_args!(
                "the application consumes no queue, so a batch of `{queue}` is handed back"
            ),
        );
        return batch.retry_all(JsValue::UNDEFINED);
    };
    let consuming = Consuming {
        queues,
        once: host.once.as_deref(),
    };
    let mut settled = Vec::with_capacity(messages.len());
    for one in &messages {
        let id = one.id().map(String::from).unwrap_or_default();
        let body = one.body().ok().and_then(|body| text(&body));
        let attempts = one.attempts();
        settled.push(
            consuming
                .settle(&queue, &id, body.as_deref(), attempts)
                .await,
        );
    }
    let mut first = First::new();
    for (one, settled) in messages.iter().zip(&settled) {
        first.keep(match settled {
            Settled::Ack => one.ack(),
            Settled::Retry { delay } => one.retry(delayed(*delay)),
            Settled::Aside(_) => Ok(()),
        });
    }
    first.keep(set_aside(&host, &env, &messages, &settled).await);
    afterwards(&host, &Kept::by(ctx));
    first.into_result()
}

/// The body of a message as text: itself where it is one, nothing where it
/// is bytes, and its JSON where it is another value, as a producer that
/// sends JSON sends it.
fn text(body: &JsValue) -> Option<String> {
    if let Some(text) = body.as_string() {
        return Some(text);
    }
    if body.is_instance_of::<ArrayBuffer>() || ArrayBuffer::is_view(body) {
        return None;
    }
    JSON::stringify(body).ok().and_then(|json| json.as_string())
}

/// The options of a retry held back `delay` seconds, or none, which holds
/// it back the delay its consumer is configured with.
fn delayed(delay: Option<u32>) -> JsValue {
    let Some(delay) = delay else {
        return JsValue::UNDEFINED;
    };
    let options = Dictionary::new();
    let set = Reflect::set(&options, &"delaySeconds".into(), &JsValue::from(delay));
    if set.is_err() {
        return JsValue::UNDEFINED;
    }
    options.into()
}

/// Sends the letter of each message of `messages` that was set aside to
/// the Worker's dead-letter queue, and acknowledges the message once its
/// letter was sent; a message whose letter was not sent is retried, so
/// that it is not lost.
///
/// # Errors
///
/// The first that the runtime threw, once every message is settled.
async fn set_aside(
    host: &Host,
    env: &Env,
    messages: &[Message],
    settled: &[Settled],
) -> Result<(), JsValue> {
    let app = Some(host.app.as_ref());
    let aside: Vec<usize> = settled
        .iter()
        .enumerate()
        .filter(|(_, one)| matches!(one, Settled::Aside(_)))
        .map(|(at, _)| at)
        .collect();
    if aside.is_empty() {
        return Ok(());
    }
    let mut first = First::new();
    let mut settle = |at: &[usize], sent: bool| {
        for one in at.iter().filter_map(|at| messages.get(*at)) {
            first.keep(if sent {
                one.ack()
            } else {
                one.retry(JsValue::UNDEFINED)
            });
        }
    };
    let Some(binding) = host.dead_letters.as_deref() else {
        said(
            app,
            format_args!(
                "the Worker names no dead-letter queue, so {} messages set aside are handed back",
                aside.len()
            ),
        );
        settle(&aside, false);
        return first.into_result();
    };
    let Ok(dead) = env.binding(binding) else {
        said(app, Unserved::Unbound(binding.to_owned()));
        settle(&aside, false);
        return first.into_result();
    };
    let dead: Queue = dead.unchecked_into();
    let letters = letters(settled);
    for (at, refused) in &letters.unsent {
        said(app, format_args!("a letter was not sent: {refused}"));
        settle(&[*at], false);
    }
    for (at, batch) in letters.batches {
        let failed = sent(&dead, &batch).await.err();
        if let Some(failed) = &failed {
            said(app, format_args!("the letters were not sent: {failed}"));
        }
        settle(&at, failed.is_none());
    }
    first.into_result()
}
