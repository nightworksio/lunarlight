//! A firing of the Worker's cron trigger.

use lunarlight_apart::apart;
use lunarlight_log::{Level, Log as _};
use lunarlight_moth::Hold;
use lunarlight_moth_fetch_handler::{Build, Console, Erased};
use lunarlight_queue::Polled;
use wasm_bindgen::JsValue;
use worker::worker_sys::{Context, ScheduledEvent};

use super::{Kept, afterwards, again, woken};
use crate::pure::jobs::{Firing, fire};
use crate::pure::unserved::Unserved;
use crate::wasm::console::{said, thrown};
use crate::wasm::env::Env;
use crate::wasm::host::{Host, Worker, started};

/// The Worker's `scheduled`: the jobs of the application that `build`
/// makes that name the trigger that fired, or else those that fell due since
/// it last did, a poll of the queue the
/// Worker keeps itself, where it has one, and then the work the
/// application does once they have run, handed to `ctx`. Each job they wake
/// runs at its instant within `ctx`'s `waitUntil`, as one an answer wakes does.
///
/// # Errors
///
/// An error naming the jobs that failed, so that the platform counts the
/// firing as failed, or saying that the queue could not be polled, or that
/// the application did not start.
pub async fn scheduled<C, K, M, F>(
    build: F,
    event: &ScheduledEvent,
    env: JsValue,
    ctx: &Context,
) -> Result<(), JsValue>
where
    C: Send + Sync + 'static,
    K: Hold,
    M: 'static,
    F: Build<Env, Worker<C, K>, M>,
{
    let event = again(event);
    let ctx = again(ctx);
    apart(async move { scheduled_apart::<C, K, M, F>(build, &event, env, &ctx).await }).await
}

/// What [`scheduled`] answers, in the turn of its own event.
async fn scheduled_apart<C, K, M, F>(
    build: F,
    event: &ScheduledEvent,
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
    let cron = event.cron()?;
    let firing = Firing {
        cron: &cron,
        milliseconds: event.scheduled_time()?,
    };
    let mut wakes = Vec::new();
    let app = host.app.as_ref();
    let fired = fire(app, firing, &host.crons, host.every, &mut wakes).await;
    let polled = polled(&host).await;
    let kept = Kept::by(ctx);
    afterwards(&host, &kept);
    for wake in wakes {
        woken(&host, wake, &kept);
    }
    fired.map_err(|unfired| thrown(&unfired))?;
    polled
}

/// Polls the queue the Worker of `host` keeps itself, where it has one and
/// its application consumes any, and writes what came of it where a message
/// was handled.
async fn polled(host: &Host) -> Result<(), JsValue> {
    let (Some(polling), Some(queues)) = (&host.polled, host.app.queues()) else {
        return Ok(());
    };
    let (polled, broke) = polling.poll(queues).await;
    if polled != Polled::default() {
        Console.write(&host.app.host_line(Level::Info, &polled.to_string()));
    }
    let Some(broke) = broke else {
        return Ok(());
    };
    said(
        Some(host.app.as_ref()),
        format_args!("the queues could not be polled: {broke}"),
    );
    Err(thrown(&"the queues could not be polled"))
}
