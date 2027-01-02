//! A request of the Worker's, answered or sent on to an object.

use lunarlight_apart::apart;
use lunarlight_moth::{Hold, Response as Answer, Wake};
use lunarlight_moth_fetch_handler::{Answered, Build, Erased, respond};
use lunarlight_store_js::message as thrown_message;
use lunarlight_withheld::Quoted;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::web_sys::Request;
use worker::worker_sys::{Context, DurableObjectNamespace};

use super::{Kept, afterwards, again, answered, head_of, unserved, woken};
use crate::pure::application::Application;
use crate::pure::unserved::Unserved;
use crate::wasm::console::said;
use crate::wasm::env::Env;
use crate::wasm::host::{Worker, started};

/// The Worker's `fetch`: `request`, answered by the application that
/// `build` makes, or sent on to the Durable Object that holds its
/// connection. The work the application does once it has answered is
/// handed to `ctx`, the event's, which keeps the isolate running until it
/// is done, and so is a job its answer woke, which runs at its instant.
///
/// # Errors
///
/// What the runtime threw as the response was made.
pub async fn fetch<C, K, M, F>(build: F, request: &Request, env: JsValue, ctx: &Context) -> Answered
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let request = again(request);
    let ctx = again(ctx);
    apart(async move { fetch_apart::<C, K, M, F>(build, &request, env, &ctx).await }).await
}

/// What [`fetch`] answers, in the turn of its own event.
async fn fetch_apart<C, K, M, F>(
    build: F,
    request: &Request,
    env: JsValue,
    ctx: &Context,
) -> Answered
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let env = Env::new(env);
    let Some(host) = started(&env, &Erased::<F, Worker<C, K>, M>::new(build)).await else {
        return unserved(None, &Unserved::Unstarted);
    };
    let mut head = match head_of(request) {
        Ok(head) => head,
        Err(unreceived) => {
            return unserved(Some(host.app.as_ref()), &Unserved::Head(unreceived));
        }
    };
    if let Some(forward) = &host.forward
        && let Some(object) = (forward.by)(&head)
    {
        let app = host.app.as_ref();
        return forwarded(app, &env, &forward.binding, &object, request).await;
    }
    let kept = Kept::by(ctx);
    head.extensions.insert(kept.lasting());
    let mut wake = None;
    let seen = |answer: &mut Answer| wake = Wake::taken(answer);
    let answer = answered(host.app.as_ref(), head, request, None, seen, |_| {}).await;
    afterwards(&host, &kept);
    if let Some(wake) = wake {
        woken(&host, wake, &kept);
    }
    answer
}

/// `request`, sent on to the object `object` of the namespace bound as
/// `binding`, and the object's answer; what went wrong is written through
/// `app`'s redactor.
async fn forwarded(
    app: &dyn Application,
    env: &Env,
    binding: &str,
    object: &str,
    request: &Request,
) -> Answered {
    let Ok(namespace) = env.binding(binding) else {
        return unserved(Some(app), &Unserved::Unbound(binding.to_owned()));
    };
    let namespace: DurableObjectNamespace = namespace.unchecked_into();
    let sending = namespace
        .get_by_name(object)
        .and_then(|stub| stub.fetch_with_request(request));
    let answer = match sending {
        Ok(sending) => JsFuture::from(sending).await,
        Err(thrown) => Err(thrown),
    };
    match answer {
        Ok(answer) => Ok(answer.unchecked_into()),
        Err(thrown) => {
            said(
                Some(app),
                format_args!(
                    "{}: {}",
                    Unserved::Unforwarded,
                    Quoted::new(thrown_message(&thrown))
                ),
            );
            respond(&Unserved::Unforwarded.sent())
        }
    }
}
