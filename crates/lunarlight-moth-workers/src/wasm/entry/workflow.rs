//! A run of a workflow's instance.

use std::rc::Rc;

use lunarlight_apart::apart;
use lunarlight_http::isomorphic_bytes;
use lunarlight_moth::Hold;
use lunarlight_moth_fetch_handler::{Build, Erased};
use lunarlight_rand::SystemRandom;
use lunarlight_store_js::member;
use lunarlight_workflow::{InstanceId, WorkflowName};
use wasm_bindgen::{JsCast, JsValue};

use crate::pure::settle::{First, thrown_by};
use crate::pure::unserved::Unserved;
use crate::wasm::console::{said, thrown};
use crate::wasm::env::Env;
use crate::wasm::host::{Worker, started};
use crate::wasm::workflows::Platform;

/// The run of `Flow` of [`ENTRY`](crate::ENTRY): the instance that `event`
/// names, of a workflow of the application that `build` makes, its steps
/// recorded as the platform's through `step`.
///
/// The platform calls it again after a restart, and as a sleep ends where it
/// let go of the run meanwhile, which it may or may not; each step recorded
/// answers its value, and the run goes on at the first that was not.
///
/// # Errors
///
/// An error saying why the run stopped, which ends the instance as failed:
/// the application did not start, the instance's
/// input is none this host wrote, or the workflow stopped it. Where the
/// run stopped because a step of the platform's threw, it throws what that
/// step threw, which the platform deals with as its own.
pub async fn workflow<C, K, M, F>(
    build: F,
    event: JsValue,
    step: JsValue,
    env: JsValue,
) -> Result<JsValue, JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    apart(async move { workflow_apart::<C, K, M, F>(build, event, step, env).await }).await
}

/// What [`workflow`] answers, in the turn of its own event.
async fn workflow_apart<C, K, M, F>(
    build: F,
    event: JsValue,
    step: JsValue,
    env: JsValue,
) -> Result<JsValue, JsValue>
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
    let app = host.app.as_ref();
    let workflows = app.workflows();
    let payload = member(&event, "payload");
    let read = |name: &str| member(&payload, name).as_string();
    let unread = || thrown(&"the instance's input is none this host wrote");
    let workflow = read("workflow").ok_or_else(unread)?;
    let workflow = WorkflowName::new(&workflow).map_err(|misnamed| thrown(&misnamed))?;
    let id = read("id").ok_or_else(unread)?;
    let id = InstanceId::new(&id).map_err(|misnamed| thrown(&misnamed))?;
    let input = read("input")
        .and_then(|input| isomorphic_bytes(&input).ok())
        .ok_or_else(unread)?;
    // The instant the platform made the instance at, in milliseconds: the
    // same on every run of it, and another for an instance made again
    // under its id, so it names the instance's start.
    let made = member(&event, "timestamp");
    let made = made
        .dyn_ref::<js_sys::Date>()
        .map(js_sys::Date::get_time)
        .or_else(|| made.as_f64())
        .filter(|millis| millis.is_finite())
        .ok_or_else(|| thrown(&"the platform gave no instant the instance was made at"))?;
    let told = Rc::clone(&host);
    let say = move |line: &str| said(Some(told.app.as_ref()), line);
    let platform = Platform::new(step, format!("{made:.0}"), Rc::new(say));
    let platform_threw = platform.thrown();
    let ran = workflows
        .run(&workflow, &id, &input, platform, SystemRandom)
        .await;
    ran.map(|()| JsValue::UNDEFINED).map_err(|stopped| {
        said(
            Some(app),
            format_args!("the workflow `{workflow}` stopped its instance `{id}`: {stopped}"),
        );
        // A run stopped because a step of the platform's threw throws what
        // the platform threw, so that the platform does with it what it
        // does with any error of its own, as a run over a store leaves a
        // store that did not answer to the next run; any other stop is
        // what the workflow finally did, and is thrown as itself.
        thrown_by(&stopped, platform_threw.replace(First::new()), || {
            thrown(&stopped)
        })
    })
}
